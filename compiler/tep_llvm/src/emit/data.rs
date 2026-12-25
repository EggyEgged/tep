use super::*;

impl Emitter<'_> {
    pub(super) fn tag_ty(&self, t: &Ty) -> String {
        let (def, _) = self.program.world.def(t).unwrap();
        if let Some(repr) = &def.repr {
            return format!("i{}", &repr[1..]);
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
            return self.ty(&Ty::Tuple(world.fields(t)));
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
        if let Some(v) = variant {
            if self.program.world.def(out).unwrap().0.repr.is_some() {
                return v.to_string();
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
        match tag.as_str() {
            "i32" => raw,
            "i64" => self.reg(format!("trunc {tag} {raw} to i32")),
            _ => self.reg(format!("zext {tag} {raw} to i32")),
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
        self.reg(format!("load {ty}, ptr {ptr}"))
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
