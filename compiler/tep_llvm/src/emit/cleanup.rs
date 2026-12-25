//! Internal drop glue is specialized once per concrete type. All calls take a pointer
//! to a single valid owned value. Runtime flags protect partially initialized locals.
use super::*;
impl Emitter<'_> {
    pub(super) fn drop_name(&mut self, t: &Ty) -> String {
        let id = self.drops.len();
        let n = self.drops.entry(t.clone()).or_insert(id);
        format!("@tep.drop.{n}")
    }
    fn call_drop(&mut self, t: &Ty, ptr: &str) {
        let function = self.drop_name(t);
        self.line(format!("  call void {function}(ptr {ptr})"));
    }
    pub(super) fn destroy(&mut self, body: &Body, place: &Place, flag: Option<usize>) {
        let id = self.id();
        if let Some(flag) = flag {
            let initialized = self.reg(format!("load i1, ptr %flag{flag}"));
            self.line(format!(
                "  br i1 {initialized}, label %drop{id}, label %resume{id}"
            ));
            self.line(format!("drop{id}:"));
            self.line(format!("  store i1 false, ptr %flag{flag}"));
        }
        let ptr = self.address(body, place);
        let t = self.program.world.place_ty(body, place);
        if body.locals[place.base].cursor {
            debug_assert!(place.path.is_empty());
            let elem = t.sequence_item().unwrap();
            let data = self.reg(format!("load ptr, ptr {ptr}"));
            if self.program.world.needs_drop(elem) {
                let ty = self.ty(&t);
                let buffer = self.reg(format!("load {ty}, ptr {ptr}"));
                let len = self.reg(format!("extractvalue {ty} {buffer}, 1"));
                let start = self.reg(format!("extractvalue {ty} {buffer}, 2"));
                let rest = self.reg(format!("sub i64 {len}, {start}"));
                let suffix = self.reg(format!(
                    "getelementptr {}, ptr {data}, i64 {start}",
                    self.ty(elem)
                ));
                self.drop_sequence(elem, &suffix, &rest);
            }
            self.declare("void @tep_rt_free(ptr)");
            self.line(format!("  call void @tep_rt_free(ptr {data})"));
        } else {
            self.call_drop(&t, &ptr);
        }
        if flag.is_some() {
            self.line(format!("  br label %resume{id}"));
            self.line(format!("resume{id}:"));
        }
    }
    pub(super) fn emit_drops(&mut self) {
        let mut next = 0;
        while next < self.drops.len() {
            let ty = self
                .drops
                .iter()
                .find(|(_, n)| **n == next)
                .unwrap()
                .0
                .clone();
            let name = self.drop_name(&ty);
            self.next = 0;
            self.line(format!("define internal void {name}(ptr %self) {{"));
            self.line("entry:");
            if let Some((def, _)) = self.program.world.def(&ty)
                && let Some(dtor) = &def.destructor
            {
                self.line(format!("  call {{}} @tep.{dtor}(ptr %self)"));
            }
            self.drop_contents(&ty);
            self.line("  ret void");
            self.line("}");
            next += 1;
        }
    }
    fn drop_contents(&mut self, t: &Ty) {
        let world = &self.program.world;
        let ty = self.ty(t);
        if let Ty::Adt(name, args) = t
            && name == "Box"
            && matches!(args.first(), Some(Ty::Dyn(_)))
        {
            let pair = self.reg(format!("load {ty}, ptr %self"));
            let data = self.reg(format!("extractvalue {ty} {pair}, 0"));
            let vtable = self.reg(format!("extractvalue {ty} {pair}, 1"));
            let drop_fn = self.reg(format!("load ptr, ptr {vtable}"));
            self.line(format!("  call void {drop_fn}(ptr {data})"));
            self.declare("void @tep_rt_free(ptr)");
            self.line(format!("  call void @tep_rt_free(ptr {data})"));
            return;
        }
        if let Ty::Adt(name, args) = t
            && name == "VecIntoIter"
        {
            let cursor = self.reg(format!("load {ty}, ptr %self"));
            let data = self.reg(format!("extractvalue {ty} {cursor}, 0"));
            let start = self.reg(format!("extractvalue {ty} {cursor}, 1"));
            let end = self.reg(format!("extractvalue {ty} {cursor}, 2"));
            let elem = &args[0];
            if world.needs_drop(elem) {
                let rest = self.reg(format!("sub i64 {end}, {start}"));
                let suffix = self.reg(format!(
                    "getelementptr {}, ptr {data}, i64 {start}",
                    self.ty(elem)
                ));
                self.drop_sequence(elem, &suffix, &rest);
            }
            self.declare("void @tep_rt_free(ptr)");
            self.line(format!("  call void @tep_rt_free(ptr {data})"));
            return;
        }
        if t.is_buffer() || t.is_adt("Box") {
            let data = self.reg("load ptr, ptr %self");
            if let Some(elem) = t.sequence_item() {
                let ptr = self.reg(format!("getelementptr {ty}, ptr %self, i32 0, i32 1"));
                let len = self.reg(format!("load i64, ptr {ptr}"));
                self.drop_sequence(elem, &data, &len)
            } else if let Ty::Adt(name, ts) = t
                && name == "Box"
                && world.needs_drop(&ts[0])
            {
                self.call_drop(&ts[0], &data);
            }
            self.declare("void @tep_rt_free(ptr)");
            self.line(format!("  call void @tep_rt_free(ptr {data})"));
            return;
        }
        if let Ty::Array(elem, n) = t {
            self.drop_sequence(elem, "%self", &n.to_string());
            return;
        }
        if let Some((def, _)) = world.def(t)
            && def.is_enum()
        {
            let tag_ty = self.tag_ty(t);
            let tag = self.reg(format!("load {tag_ty}, ptr %self"));
            let mut arms = vec![];
            for i in 0..def.variants.len() {
                let payload = Ty::tuple(world.payload(t, i));
                if world.needs_drop(&payload) {
                    arms.push((i, payload));
                }
            }
            self.line(format!("  switch {tag_ty} {tag}, label %done ["));
            for (i, _) in &arms {
                self.line(format!("    {tag_ty} {i}, label %arm{i}"));
            }
            self.line("  ]");
            for (index, payload) in arms {
                self.line(format!("arm{index}:"));
                let ptr = self.reg(format!(
                    "getelementptr {ty}, ptr %self, i32 0, i32 {}",
                    index + 1
                ));
                self.call_drop(&payload, &ptr);
                self.line("  br label %done");
            }
            self.line("done:");
            return;
        }
        for (i, field) in world.fields(t).iter().enumerate() {
            if !world.needs_drop(field) {
                continue;
            }
            let ptr = self.reg(format!("getelementptr {ty}, ptr %self, i32 0, i32 {i}"));
            self.call_drop(field, &ptr);
        }
    }
    pub(super) fn drop_sequence(&mut self, elem: &Ty, base: &str, len: &str) {
        if !self.program.world.needs_drop(elem) {
            return;
        }
        let size = self.ty(&Ty::USIZE);
        let ty = self.ty(elem);
        // A preheader gives the phi an explicit predecessor even at an
        // inlined clear site in a block that already contains bounds checks.
        let id = self.id();
        self.line(format!("  br label %start{id}"));
        self.line(format!("start{id}:"));
        self.line(format!("  br label %test{id}"));
        self.line(format!("test{id}:"));
        self.line(format!(
            "  %i{id} = phi {size} [ 0, %start{id} ], [ %next{id}, %element{id} ]"
        ));
        let more = self.reg(format!("icmp ult {size} %i{id}, {len}"));
        self.line(format!(
            "  br i1 {more}, label %element{id}, label %done{id}"
        ));
        self.line(format!("element{id}:"));
        let ptr = self.reg(format!("getelementptr {ty}, ptr {base}, {size} %i{id}"));
        self.call_drop(elem, &ptr);
        self.line(format!("  %next{id} = add {size} %i{id}, 1"));
        self.line(format!("  br label %test{id}"));
        self.line(format!("done{id}:"));
    }
}
