//! LLVM debug records and DWARF types derived from the checked program.
//! Keep the emitter's executable instructions identical when symbols are off.
use super::*;
use tep_compiler::{World, layout::Layout};

pub(super) struct DebugInfo<'a> {
    world: &'a World,
    sources: &'a Sources,
    nodes: Vec<String>,
    types: BTreeMap<Ty, usize>,
    files: BTreeMap<usize, usize>,
    scope: usize,
    locations: BTreeMap<(usize, usize), usize>,
    marks: Vec<(usize, usize)>,
}

// LLVM string literals escape individual bytes, including those in filenames.
fn quote(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if (32..127).contains(&byte) && !matches!(byte, b'"' | b'\\') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "\\{byte:02X}");
        }
    }
    out
}

impl<'a> DebugInfo<'a> {
    pub(super) fn new(world: &'a World, sources: &'a Sources, optimized: bool) -> Self {
        let mut info = Self {
            world,
            sources,
            nodes: Vec::new(),
            types: BTreeMap::new(),
            files: BTreeMap::new(),
            scope: 0,
            locations: BTreeMap::new(),
            marks: Vec::new(),
        };
        info.file(0);
        // Use C expressions in debuggers until tep gets a DW_LANG code.
        info.node(format!(
            r#"distinct !DICompileUnit(language: DW_LANG_C11, file: !0, producer: "tep {}", isOptimized: {optimized}, runtimeVersion: 0, emissionKind: FullDebug, nameTableKind: None)"#,
            env!("CARGO_PKG_VERSION")
        ));
        info.node(r#"!{i32 2, !"Dwarf Version", i32 4}"#.into());
        info.node(r#"!{i32 2, !"Debug Info Version", i32 3}"#.into());
        info
    }

    fn node(&mut self, text: String) -> usize {
        let id = self.nodes.len();
        self.nodes.push(text);
        id
    }

    fn list(&mut self, ids: &[usize]) -> usize {
        let refs = ids.iter().map(|id| format!("!{id}")).collect::<Vec<_>>();
        self.node(format!("!{{{}}}", refs.join(", ")))
    }

    pub(super) fn finish(self, ir: &mut String) {
        ir.push_str("!llvm.dbg.cu = !{!1}\n!llvm.module.flags = !{!2, !3}\n");
        for (id, metadata) in self.nodes.into_iter().enumerate() {
            let _ = writeln!(ir, "!{id} = {metadata}");
        }
    }

    fn file(&mut self, id: usize) -> usize {
        if let Some(metadata) = self.files.get(&id) {
            return *metadata;
        }
        let path = &self.sources[id].path;
        let dir = path.parent().unwrap_or(std::path::Path::new("."));
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let metadata = self.node(format!(
            r#"!DIFile(filename: "{}", directory: "{}")"#,
            quote(&name),
            quote(&dir.to_string_lossy())
        ));
        self.files.insert(id, metadata);
        metadata
    }

    fn location(&mut self, span: Span) -> usize {
        if let Some(id) = self.locations.get(&(span.file, span.start)) {
            return *id;
        }
        let (line, column) = self.sources[span.file].location(span.start);
        let column = u16::try_from(column).unwrap_or(0);
        let id = self.node(format!(
            "!DILocation(line: {line}, column: {column}, scope: !{})",
            self.scope
        ));
        self.locations.insert((span.file, span.start), id);
        id
    }

    fn function(&mut self, body: &Body, symbol: &str) -> String {
        let sig = &self.world.functions[&body.name];
        let file = self.file(sig.span.file);
        let line = self.sources[sig.span.file].line(sig.span.start) + 1;
        let types = std::iter::once(&sig.output)
            .chain(&sig.args)
            .map(|ty| self.ty(ty, 0))
            .collect::<Vec<_>>();
        let list = self.list(&types);
        let signature = self.node(format!("!DISubroutineType(types: !{list})"));
        self.scope = self.node(format!(
            r#"distinct !DISubprogram(name: "{}", linkageName: "{}", scope: !{file}, file: !{file}, line: {line}, type: !{signature}, scopeLine: {line}, spFlags: DISPFlagDefinition, unit: !1)"#,
            quote(&body.name), quote(symbol)
        ));
        self.locations.clear();
        format!(" !dbg !{}", self.scope)
    }

    fn locals(&mut self, body: &Body, code: &mut String) {
        for (index, local) in body.locals.iter().enumerate() {
            let Some(name) = &local.name else { continue };
            let file = self.file(local.span.file);
            let line = self.sources[local.span.file].line(local.span.start) + 1;
            // Async parameters are stored in the heap frame, not passed to poll.
            let arg = if index < body.args && !self.world.functions[&body.name].async_ {
                format!("arg: {}, ", index + 1)
            } else {
                String::new()
            };
            let ty = self.ty(&local.ty, 0);
            let var = self.node(format!(
                r#"!DILocalVariable(name: "{}", {arg}scope: !{}, file: !{file}, line: {line}, type: !{ty})"#,
                quote(name), self.scope
            ));
            let loc = self.location(local.span);
            let _ = writeln!(
                code,
                "  #dbg_declare(ptr %l{index}, !{var}, !DIExpression(), !{loc})"
            );
        }
    }

    fn ty(&mut self, ty: &Ty, depth: usize) -> usize {
        if let Some(id) = self.types.get(ty) {
            return *id;
        }
        // Allocate first so Box[Node] can refer back to Node.
        let id = self.node(String::new());
        self.types.insert(ty.clone(), id);
        let name = quote(&ty.to_string());
        let layout = self.world.layout(ty, Span::default()).ok();
        let bits = layout.as_ref().map_or(0, |l| l.size.saturating_mul(8));
        let basic = |encoding: &str| {
            format!(r#"!DIBasicType(name: "{name}", size: {bits}, encoding: DW_ATE_{encoding})"#)
        };
        let pointer = |inner| {
            format!("!DIDerivedType(tag: DW_TAG_pointer_type, baseType: !{inner}, size: {bits})")
        };
        let record = match ty {
            _ if depth > 96 || layout.is_none() => format!(
                r#"!DICompositeType(tag: DW_TAG_structure_type, name: "{name}", size: {bits}, flags: DIFlagFwdDecl)"#
            ),
            Ty::Int(n) if n.signed => basic("signed"),
            Ty::Int(_) | Ty::Char => basic("unsigned"),
            Ty::Bool => basic("boolean"),
            Ty::Float(_) => basic("float"),
            Ty::Raw(_, t) | Ty::Ref(_, t) if t.sized() => pointer(self.ty(t, depth + 1)),
            Ty::Adt(n, args) if n == "Box" && args[0].sized() => {
                pointer(self.ty(&args[0], depth + 1))
            }
            Ty::Array(t, n) => {
                let inner = self.ty(t, depth + 1);
                let range = self.node(format!("!DISubrange(count: {n})"));
                let list = self.list(&[range]);
                format!(
                    "!DICompositeType(tag: DW_TAG_array_type, baseType: !{inner}, size: {bits}, elements: !{list})"
                )
            }
            _ => self.aggregate(ty, id, &name, &layout.unwrap(), depth),
        };
        self.nodes[id] = record;
        id
    }

    fn aggregate(
        &mut self,
        ty: &Ty,
        id: usize,
        name: &str,
        layout: &Layout,
        depth: usize,
    ) -> String {
        let bits = layout.size.saturating_mul(8);
        let mut fields = Vec::new();
        let mut kind = "structure";
        let mut bitfields = &[][..];
        let def = self.world.def(ty).map(|(d, _)| d);
        if ty.is_buffer() || matches!(ty, Ty::Ref(_, t) if matches!(**t, Ty::Str | Ty::Slice(_))) {
            let elem = match ty {
                Ty::Ref(_, t) => t.sequence_item(),
                _ => ty.sequence_item(),
            };
            let data = Ty::Raw(false, Box::new(elem.cloned().unwrap_or(Ty::U8)));
            fields.push(("data".to_string(), data));
            fields.push(("len".to_string(), Ty::USIZE));
            if ty.is_buffer() {
                fields.push(("capacity".to_string(), Ty::USIZE));
            }
        } else if let Some(d) = def
            && d.is_enum()
        {
            if let Some(repr) = &d.repr {
                let base = self.ty(
                    &Ty::primitive(repr).expect("checked representation"),
                    depth + 1,
                );
                let variants = d
                    .variants
                    .iter()
                    .map(|v| {
                        self.node(format!(
                            r#"!DIEnumerator(name: "{}", value: {}, isUnsigned: true)"#,
                            quote(&v.name),
                            v.discriminant
                        ))
                    })
                    .collect::<Vec<_>>();
                let list = self.list(&variants);
                return format!(
                    r#"!DICompositeType(tag: DW_TAG_enumeration_type, name: "{name}", size: {bits}, baseType: !{base}, elements: !{list})"#
                );
            }
            fields.push((
                "__tag".to_string(),
                if d.variants.len() <= 256 {
                    Ty::U8
                } else {
                    Ty::U32
                },
            ));
            for (i, variant) in d.variants.iter().enumerate() {
                fields.push((variant.name.clone(), Ty::tuple(self.world.payload(ty, i))));
            }
        } else {
            if let Some(d) = def {
                if d.storage.union {
                    kind = "union";
                }
                bitfields = &d.storage.bits;
            }
            for (i, t) in self.world.fields(ty).into_iter().enumerate() {
                let field = def
                    .and_then(|d| d.fields.get(i))
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| format!("_{i}"));
                fields.push((field, t));
            }
        }
        let mut members = Vec::new();
        for (i, ((field, t), offset)) in fields.iter().zip(&layout.offsets).enumerate() {
            let base = self.ty(t, depth + 1);
            let (offset, width, flags) = if let Some(&(shift, width)) = bitfields.get(i) {
                (
                    u64::from(shift),
                    u64::from(width),
                    ", flags: DIFlagBitField, extraData: i64 0",
                )
            } else {
                let bytes = self.world.layout(t, Span::default()).map_or(0, |l| l.size);
                (offset.saturating_mul(8), bytes.saturating_mul(8), "")
            };
            members.push(self.node(format!(
                r#"!DIDerivedType(tag: DW_TAG_member, name: "{}", scope: !{id}, baseType: !{base}, size: {width}, offset: {offset}{flags})"#,
                quote(field)
            )));
        }
        let list = self.list(&members);
        format!(
            r#"!DICompositeType(tag: DW_TAG_{kind}_type, name: "{name}", size: {bits}, elements: !{list})"#
        )
    }
}

impl Emitter<'_> {
    pub(super) fn debug_function(&mut self, body: &Body, symbol: &str) -> String {
        self.debug
            .as_mut()
            .map(|info| info.function(body, symbol))
            .unwrap_or_default()
    }

    // The optimizer may inline the entire program into a C entry point.
    // An artificial scope preserves the inlined call chain in that case.
    pub(super) fn debug_bridge(&mut self, name: &str, symbol: &str) -> String {
        let Some(info) = &mut self.debug else {
            return String::new();
        };
        let file = info.file(info.world.functions[name].span.file);
        let list = info.list(&[]);
        let signature = info.node(format!("!DISubroutineType(types: !{list})"));
        let scope = info.node(format!(
            r#"distinct !DISubprogram(name: "{}", scope: !{file}, file: !{file}, type: !{signature}, flags: DIFlagArtificial, spFlags: DISPFlagDefinition, unit: !1)"#,
            quote(symbol)
        ));
        let loc = info.node(format!("!DILocation(line: 0, scope: !{scope})"));
        info.marks.push((self.code.len(), loc));
        format!(" !dbg !{scope}")
    }

    pub(super) fn debug_locals(&mut self, body: &Body) {
        if let Some(info) = &mut self.debug {
            info.locals(body, &mut self.code);
        }
    }

    pub(super) fn debug_location(&mut self, inst: &Instruction) {
        if matches!(inst.kind, Op::Set(..) | Op::Bounds(..)) {
            self.debug_span(inst.span);
        }
    }

    pub(super) fn debug_span(&mut self, span: Span) {
        if let Some(info) = &mut self.debug {
            let location = info.location(span);
            info.marks.push((self.code.len(), location));
        }
    }

    // Annotate the MIR instruction ranges after lowering. Nested emission
    // temporarily swaps in separate code buffers for worker trampolines,
    // which must not inherit a lexical scope in another function.
    pub(super) fn debug_instructions(&mut self) {
        let Some(info) = &mut self.debug else { return };
        let Some(&(start, _)) = info.marks.first() else {
            return;
        };
        let body = self.code.split_off(start);
        let mut marks = info.marks.drain(..).peekable();
        let mut pos = start;
        let mut loc = 0;
        for line in body.lines() {
            while marks.peek().is_some_and(|(offset, _)| *offset <= pos) {
                loc = marks.next().unwrap().1;
            }
            self.code.push_str(line);
            if line.starts_with("  ") {
                let _ = write!(self.code, ", !dbg !{loc}");
            }
            self.code.push('\n');
            pos += line.len() + 1;
        }
    }
}
