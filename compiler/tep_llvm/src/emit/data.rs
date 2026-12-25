use super::*;

impl Emitter<'_> {
    pub(super) fn tag_ty(&self, t: &Ty) -> String {
        let (def, _) = self.program.world.def(t).unwrap();
        if let Some(repr) = &def.repr {
            return self.ty(&Ty::primitive(repr).expect("integer repr"));
        }
        if def.variants.len() <= 256 {
            "i8".into()
        } else {
            "i32".into()
        }
    }
    pub(super) fn nominal(&self, t: &Ty) -> String {
        let world = &self.program.world;
        let (def, _) = world.def(t).expect("checked nominal type");
        if !def.is_enum() {
            if def.storage.overlaps() {
                let bytes = world.layout(t, def.span).expect("validated layout").size;
                return format!("i{}", bytes * 8);
            }
            let mut fields = world
                .fields(t)
                .iter()
                .map(|t| self.ty(t))
                .collect::<Vec<_>>();
            if let Some(align) = def.storage.align {
                // A trailing zero-length array raises ABI alignment and stride
                // without changing any source-level field index or offset.
                let marker = if align == 16 {
                    "<2 x i64>".to_owned()
                } else if align == 8 {
                    "<1 x i64>".to_owned()
                } else {
                    format!("i{}", align * 8)
                };
                fields.push(format!("[0 x {marker}]"));
            }
            let record = format!("{{ {} }}", fields.join(", "));
            return if def.storage.packed {
                format!("<{record}>")
            } else {
                record
            };
        }
        let tag = self.tag_ty(t);
        if def.repr.is_some() {
            return tag;
        }
        // Separate payload slots keep projection alignment explicit. Inactive payloads
        // are never projected, even speculatively during guard checks.
        let mut types = vec![tag];
        for i in 0..def.variants.len() {
            types.push(self.ty(&Ty::tuple(world.payload(t, i))));
        }
        format!("{{ {} }}", types.join(", "))
    }
    pub(super) fn aggregate(
        &mut self,
        body: &Body,
        out: &Ty,
        variant: Option<usize>,
        args: &[Local],
    ) -> String {
        let ty = self.ty(out);
        let mut result = "zeroinitializer".to_string();
        let mut prefix = String::new();
        if let Some((def, _)) = self.program.world.def(out) {
            if def.storage.union {
                let input = body.ty(args[0]);
                let mut value = self.load(body, args[0]);
                let word = if let Ty::Float(width) = input {
                    let word = format!("i{width}");
                    value = self.reg(format!("bitcast {} {value} to {word}", self.ty(input)));
                    word
                } else {
                    self.ty(input)
                };
                if word != ty {
                    value = self.reg(format!("zext {word} {value} to {ty}"));
                }
                return value;
            }
            if !def.storage.bits.is_empty() {
                let mut word = "0".to_owned();
                for (&arg, &(shift, width)) in args.iter().zip(&def.storage.bits) {
                    let value = self.load(body, arg);
                    let part = self.bitfield_part(&ty, &value, shift, width);
                    word = self.reg(format!("or {ty} {word}, {part}"));
                }
                return word;
            }
        }
        if let Some(v) = variant {
            let def = self.program.world.def(out).unwrap().0;
            if def.repr.is_some() {
                return def.variants[v].discriminant.to_string();
            }
            let tag = self.tag_ty(out);
            result = self.reg(format!("insertvalue {ty} {result}, {tag} {v}, 0"));
            prefix = format!("{}, ", v + 1);
        }
        for (i, &arg) in args.iter().enumerate() {
            let value = self.load(body, arg);
            let field = self.ty(body.ty(arg));
            result = self.reg(format!(
                "insertvalue {ty} {result}, {field} {value}, {prefix}{i}"
            ));
        }
        result
    }
    pub(super) fn get_tag(&mut self, body: &Body, p: &Place) -> String {
        let t = self.program.world.place_ty(body, p);
        let tag = self.tag_ty(&t);
        let address = self.address(body, p);
        let raw = self.reg(format!("load {tag}, ptr {address}"));
        if tag == "i32" || self.program.world.def(&t).unwrap().0.repr.is_some() {
            raw
        } else {
            self.reg(format!("zext {tag} {raw} to i32"))
        }
    }
    /// Unsized dereferences keep the address of their fat pointer slot. This keeps
    /// length metadata next to the data pointer for indexing and view construction.
    pub(super) fn address(&mut self, body: &Body, p: &Place) -> String {
        let mut ptr = format!("%l{}", p.base);
        let mut t = body.ty(p.base).clone();
        for projection in &p.path {
            let next = self.program.world.projection_ty(&t, projection);
            match projection {
                Projection::Deref => {
                    if let Ty::Adt(n, _) = &t
                        && let Some(kind) = tep_compiler::concurrency::builtin_concurrency_adt(
                            &self.program.world,
                            n,
                        )
                    {
                        match kind {
                            "Arc" => {
                                let handle = self.reg(format!("load ptr, ptr {ptr}"));
                                self.declare("ptr @tep_rt_arc_data(ptr)");
                                ptr = self.reg(format!("call ptr @tep_rt_arc_data(ptr {handle})"));
                            }
                            "Rc" => {
                                let handle = self.reg(format!("load ptr, ptr {ptr}"));
                                self.declare("ptr @tep_rt_rc_data(ptr)");
                                ptr = self.reg(format!("call ptr @tep_rt_rc_data(ptr {handle})"));
                            }
                            "MutexGuard" | "RwLockReadGuard" | "RwLockWriteGuard"
                            | "AsyncMutexGuard" => {
                                let field = self.reg(format!(
                                    "getelementptr {{ ptr, ptr }}, ptr {ptr}, i32 0, i32 1"
                                ));
                                ptr = self.reg(format!("load ptr, ptr {field}"));
                            }
                            _ if next.sized() => {
                                ptr = self.reg(format!("load ptr, ptr {ptr}"));
                            }
                            _ => {}
                        }
                    } else if next.sized() {
                        ptr = self.reg(format!("load ptr, ptr {ptr}"));
                    }
                }
                Projection::Field(_)
                    if self
                        .program
                        .world
                        .def(&t)
                        .is_some_and(|(d, _)| d.storage.overlaps()) => {}
                Projection::Field(i) | Projection::Variant(i) => {
                    let ty = self.ty(&t);
                    let offset = i + usize::from(matches!(projection, Projection::Variant(_)));
                    ptr = self.reg(format!(
                        "getelementptr {ty}, ptr {ptr}, i32 0, i32 {offset}"
                    ));
                }
                Projection::Index(id) => {
                    let index = self.load(body, *id);
                    if !matches!(&t, Ty::Array(..)) {
                        ptr = self.reg(format!("load ptr, ptr {ptr}"));
                    }
                    let item = self.ty(&next);
                    let size = self.ty(&Ty::USIZE);
                    ptr = self.reg(format!("getelementptr {item}, ptr {ptr}, {size} {index}"));
                }
            }
            t = next;
        }
        ptr
    }
    pub(super) fn load_place(&mut self, body: &Body, p: &Place) -> String {
        let ty = self.ty(&self.program.world.place_ty(body, p));
        let ptr = self.address(body, p);
        if let Some((d, i)) = self.program.world.record_field(body, p) {
            if d.storage.packed {
                return self.reg(format!("load {ty}, ptr {ptr}, align 1"));
            }
            if let Some(&(shift, width)) = d.storage.bits.get(i) {
                let word = self.reg(format!("load {ty}, ptr {ptr}"));
                let low = self.reg(format!("lshr {ty} {word}, {shift}"));
                return self.reg(format!("and {ty} {low}, {}", (1u128 << width) - 1));
            }
        }
        self.reg(format!("load {ty}, ptr {ptr}"))
    }
    fn bitfield_part(&mut self, ty: &str, value: &str, shift: u8, width: u8) -> String {
        let mask = (1u128 << width) - 1;
        let low = self.reg(format!("and {ty} {value}, {mask}"));
        self.reg(format!("shl {ty} {low}, {shift}"))
    }
    pub(super) fn store_place(&mut self, body: &Body, p: &Place, t: &Ty, value: &str) {
        let ptr = self.address(body, p);
        let ty = self.ty(t);
        if let Some((d, i)) = self.program.world.record_field(body, p) {
            if d.storage.packed {
                self.line(format!("  store {ty} {value}, ptr {ptr}, align 1"));
                return;
            }
            if let Some(&(shift, width)) = d.storage.bits.get(i) {
                let mask = ((1u128 << width) - 1) << shift;
                let part = self.bitfield_part(&ty, value, shift, width);
                let word = self.reg(format!("load {ty}, ptr {ptr}"));
                let cleared = self.reg(format!("and {ty} {word}, -{}", mask + 1));
                let next = self.reg(format!("or {ty} {cleared}, {part}"));
                self.line(format!("  store {ty} {next}, ptr {ptr}"));
                return;
            }
        }
        self.line(format!("  store {ty} {value}, ptr {ptr}"));
    }
    pub(super) fn sequence(&mut self, body: &Body, p: &Place) -> (String, String) {
        let address = self.address(body, p);
        if let Ty::Array(_, n) = self.program.world.place_ty(body, p) {
            return (address, n.to_string());
        }
        let ty = self.ty(&Ty::text());
        let pair = self.reg(format!("load {ty}, ptr {address}"));
        self.view(&pair)
    }
    pub(super) fn pair(&mut self, ptr: &str, len: &str) -> String {
        let ty = self.ty(&Ty::text());
        let size = self.ty(&Ty::USIZE);
        let first = self.reg(format!("insertvalue {ty} zeroinitializer, ptr {ptr}, 0"));
        self.reg(format!("insertvalue {ty} {first}, {size} {len}, 1"))
    }
    pub(super) fn slice(
        &mut self,
        body: &Body,
        p: &Place,
        range: Option<(Local, Local)>,
        span: Span,
    ) -> String {
        let (mut ptr, mut len) = self.sequence(body, p);
        if let Some((a, b)) = range {
            let lo = self.load(body, a);
            let hi = self.load(body, b);
            let size = self.ty(&Ty::USIZE);
            let inverted = self.reg(format!("icmp ugt {size} {lo}, {hi}"));
            let over = self.reg(format!("icmp ugt {size} {hi}, {len}"));
            let bad = self.reg(format!("or i1 {inverted}, {over}"));
            self.guard(&bad, span, "slice out of bounds");
            let seq = self.program.world.place_ty(body, p);
            let t = self.ty(seq.sequence_item().unwrap());
            ptr = self.reg(format!("getelementptr {t}, ptr {ptr}, {size} {lo}"));
            len = self.reg(format!("sub {size} {hi}, {lo}"));
        }
        self.pair(&ptr, &len)
    }
}
