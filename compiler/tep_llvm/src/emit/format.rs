//! Keep a bounded, nonescaping interpolation in the caller's frame. In
//! particular, a view may be passed to another function, but no code outside
//! the recognized appends may observe the String header or change its length.
use super::*;

#[derive(Default)]
pub(super) struct Formats {
    // The original temporary has a positive size. A final move into a local
    // transfers the same storage, so neither owner should free it.
    owners: BTreeMap<Local, usize>,
    receivers: BTreeSet<Local>,
}

type Site = (BlockId, usize);

struct Uses<'a> {
    body: &'a Body,
    sites: Vec<Vec<Site>>,
    ptr: u8,
}

impl<'a> Uses<'a> {
    fn collect(body: &'a Body, ptr: u8) -> Self {
        let mut sites = vec![vec![]; body.locals.len()];
        for (block, bb) in body.blocks.iter().enumerate() {
            for (index, inst) in bb.stmts.iter().enumerate() {
                let mut record = |id: Local| sites[id].push((block, index));
                match &inst.kind {
                    Op::Set(dst, rhs) => {
                        record(dst.base);
                        rhs.inputs().into_iter().for_each(record);
                    }
                    Op::Bounds(p, _) | Op::Reserve(p) | Op::Release(p) => record(p.base),
                    Op::Destroy(p, _) if !p.path.is_empty() => record(p.base),
                    _ => {}
                }
            }
            if let Term::Return(id) | Term::If(id, ..) = bb.term {
                sites[id].push((block, bb.stmts.len()));
            }
        }
        Self { body, sites, ptr }
    }

    fn assignment(&self, (block, index): Site) -> Option<(Local, &Rvalue)> {
        let Op::Set(dst, value) = &self.body.blocks[block].stmts.get(index)?.kind else {
            return None;
        };
        dst.path.is_empty().then_some((dst.base, value))
    }

    // Only accept a private constant with exactly one use. This excludes
    // mutable variables and consequently indirect stores through aliases.
    fn literal(&self, local: Local, at: Site) -> Option<&Constant> {
        let &[def, use_] = self.sites[local].as_slice() else {
            return None;
        };
        let (dst, Rvalue::Constant(c)) = self.assignment(def)? else {
            return None;
        };
        (dst == local && use_ == at && def.0 == at.0).then_some(c)
    }

    fn consumer(&self, receiver: Local, at: Site) -> Option<(Site, &Builtin, &[Local])> {
        let &[def, next] = self.sites[receiver].as_slice() else {
            return None;
        };
        if def != at || next.0 != at.0 {
            return None;
        }
        let (_, Rvalue::Builtin(op, args)) = self.assignment(next)? else {
            return None;
        };
        (args.first() == Some(&receiver)).then_some((next, op, args))
    }

    fn plan(&self, temp: Local, receivers: &mut Vec<Local>) -> Option<(usize, Option<Local>)> {
        let (&init, uses) = self.sites[temp].split_first()?;
        let (dst, Rvalue::Builtin(Builtin::BufferNew, args)) = self.assignment(init)? else {
            return None;
        };
        if dst != temp || self.literal(args[0], init)? != &Constant::Int(0) {
            return None;
        }
        let mut bytes = 0usize;
        let mut moved = None;
        let mut last = init;
        for &site in uses {
            // No back-edge can repeat an append without reinitialization.
            if site.0 != init.0 || site <= last || moved.is_some() {
                return None;
            }
            let (dst, value) = self.assignment(site)?;
            match value {
                Rvalue::Borrow(true, p) if p == &Place::new(temp) => {
                    let (call, Builtin::FormatAppend(spec), args) = self.consumer(dst, site)?
                    else {
                        return None;
                    };
                    if *spec != Default::default() {
                        return None;
                    }
                    receivers.push(dst);
                    let arg = args[1];
                    bytes = bytes.checked_add(match self.body.ty(arg) {
                        Ty::Int(i) => {
                            if i.width(self.ptr) <= 64 {
                                20
                            } else {
                                40
                            }
                        }
                        Ty::Char => 4,
                        Ty::Bool => 5,
                        t if *t == Ty::text() => {
                            let Constant::Text(s) = self.literal(arg, call)? else {
                                return None;
                            };
                            s.len()
                        }
                        _ => return None,
                    })?;
                    last = call;
                }
                Rvalue::Read(p) if p == &Place::new(temp) => {
                    let (&def, readers) = self.sites[dst].split_first()?;
                    if def != site || dst < self.body.args || self.body.locals[dst].mutable {
                        return None;
                    }
                    for &reader in readers {
                        if reader.0 != init.0 || !self.read_only(dst, reader) {
                            return None;
                        }
                    }
                    moved = Some(dst);
                }
                _ if self.read_only(temp, site) => {}
                _ => return None,
            }
        }
        (bytes > 0).then_some((bytes, moved))
    }

    fn read_only(&self, owner: Local, site: Site) -> bool {
        match self.assignment(site) {
            Some((_, Rvalue::View(p) | Rvalue::Len(p))) => p == &Place::new(owner),
            Some((recv, Rvalue::Borrow(false, p))) => {
                p == &Place::new(owner)
                    && matches!(self.consumer(recv, site), Some((_, Builtin::Print(_), _)))
            }
            _ => false,
        }
    }
}

impl Formats {
    pub(super) fn find(body: &Body, ptr: u8) -> Self {
        let mut result = Self::default();
        if !body.blocks.iter().flat_map(|b| &b.stmts).any(|s| {
            matches!(
                s.kind,
                Op::Set(_, Rvalue::Builtin(Builtin::FormatAppend(_), _))
            )
        }) {
            return result;
        }
        let uses = Uses::collect(body, ptr);
        let mut receivers = Vec::new();
        let mut budget = 256;
        for (id, decl) in body.locals.iter().enumerate().skip(body.args) {
            receivers.clear();
            if decl.name.is_none()
                && decl.ty.is_adt("String")
                && let Some((size, moved)) = uses.plan(id, &mut receivers)
                && size <= budget
            {
                budget -= size;
                result.owners.insert(id, size);
                result.receivers.extend(&receivers);
                if let Some(dst) = moved {
                    result.owners.insert(dst, 0);
                }
            }
        }
        result
    }

    pub(super) fn emit(&self, e: &mut Emitter<'_>, body: &Body, inst: &Instruction) -> bool {
        match &inst.kind {
            Op::Destroy(p, _) if self.owners.contains_key(&p.base) => true,
            Op::Set(p, Rvalue::Builtin(Builtin::BufferNew, _))
                if self.owners.contains_key(&p.base) =>
            {
                e.debug_location(inst);
                let size = self.owners[&p.base];
                let data = e.scratch(&format!("[{size} x i8]"));
                let ty = e.ty(&Ty::string());
                let ptr = e.reg(format!("insertvalue {ty} zeroinitializer, ptr {data}, 0"));
                let buf = e.reg(format!("insertvalue {ty} {ptr}, {} {size}, 2", e.word()));
                e.line(format!("  store {ty} {buf}, ptr %l{}", p.base));
                true
            }
            Op::Set(_, Rvalue::Builtin(Builtin::FormatAppend(_), args))
                if self.receivers.contains(&args[0]) =>
            {
                let t = body.ty(args[1]);
                if !matches!(t, Ty::Int(_)) && *t != Ty::text() {
                    return false;
                }
                e.debug_location(inst);
                let value = e.load(body, args[1]);
                let buf = e.load(body, args[0]);
                let word = e.word();
                let len_ptr = e.reg(format!(
                    "getelementptr {{ ptr, {word} }}, ptr {buf}, i32 0, i32 1"
                ));
                let data = e.reg(format!("load ptr, ptr {buf}"));
                let len = e.reg(format!("load {word}, ptr {len_ptr}"));
                let dest = e.reg(format!("getelementptr i8, ptr {data}, {word} {len}"));
                let count = if let Ty::Int(n) = t {
                    let (low, high, neg) = e.magnitude(n, &value);
                    let flag = e.runtime_arg("i32");
                    e.declare(format!("{word} @tep_rt_decimal(ptr, i64, i64, {flag})"));
                    e.reg(format!("call {word} @tep_rt_decimal(ptr {dest}, i64 {low}, i64 {high}, {flag} {neg})"))
                } else {
                    let (src, size) = e.view(&value);
                    e.copy_bytes(&dest, &src, &size);
                    size
                };
                let end = e.reg(format!("add {word} {len}, {count}"));
                e.line(format!("  store {word} {end}, ptr {len_ptr}"));
                true
            }
            _ => false,
        }
    }
}
