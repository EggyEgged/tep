//! Guarded versions of small, straight-line half-open range loops.
//! All proofs are non-trapping. On failure the *original* loop executes,
//! including its side effects and the source location of its first panic.
use super::*;

#[derive(Clone, Copy)]
enum Upper {
    Invariant(Local),
    // Exact induction and constants can also feed strength reduction.
    Last,
    Ceiling(u128),
    Literal(u128),
    Result(usize),
}

#[derive(Default)]
struct Proof {
    arithmetic: Vec<(&'static str, Upper, Upper)>,
    bounds: Vec<(Place, Upper)>,
    push: Option<Local>,
    sum: Option<Sum>,
    // At most one extra induction variable per version, to bound pressure.
    stride: Option<(usize, Option<usize>, u128)>,
    // Instruction positions, never just the destination (locals can be reused).
    plain: BTreeMap<usize, &'static str>,
}

fn scalar(t: &Ty) -> bool {
    matches!(t, Ty::Int(_) | Ty::Bool | Ty::Char | Ty::Float(_))
}

fn arithmetic(op: &str) -> Option<&'static str> {
    match op {
        "+" => Some("add"),
        "*" => Some("mul"),
        _ => None,
    }
}

struct Sum {
    acc: Local,
    input: Int,
    output: Int,
}

impl Sum {
    // Require exactly one widened add feeding the only write to acc.
    // Neither the operands nor the intermediate sum may be reassigned.
    fn find(body: &Body, run: &BasicBlock, pos: usize, ptr: u8) -> Option<Self> {
        let Op::Set(dst, Rvalue::Binary(op, lhs, rhs)) = &run.stmts[pos].kind else {
            return None;
        };
        if op != "+" || !dst.path.is_empty() {
            return None;
        }
        let definition = |id| {
            let mut defs = run
                .stmts
                .iter()
                .enumerate()
                .filter_map(|(i, s)| match &s.kind {
                    Op::Set(p, rv) if p.base == id => Some((i, rv)),
                    _ => None,
                });
            let one = defs.next()?;
            defs.next().is_none().then_some(one)
        };
        let (left, Rvalue::Read(acc)) = definition(*lhs)? else {
            return None;
        };
        let (right, Rvalue::Builtin(Builtin::Convert, args)) = definition(*rhs)? else {
            return None;
        };
        let (store, Rvalue::Read(source)) = definition(acc.base)? else {
            return None;
        };
        let Ty::Int(input) = *body.ty(args[0]) else {
            return None;
        };
        let Ty::Int(output) = *body.ty(dst.base) else {
            return None;
        };
        if !acc.path.is_empty()
            || source != dst
            || definition(dst.base)?.0 != pos
            || left >= pos
            || right >= pos
            || store <= pos
            || input.width(ptr) >= output.width(ptr)
            || output.width(ptr) < ptr
            || (input.signed && !output.signed)
        {
            return None;
        }
        Some(Self {
            acc: acc.base,
            input,
            output,
        })
    }
}

impl Proof {
    // Unsigned addition and multiplication are monotone until overflow.
    // Check *every* intermediate, even if a later mask discards high bits.
    fn combine(&mut self, op: &'static str, a: Upper, b: Upper) -> Upper {
        self.arithmetic.push((op, a, b));
        Upper::Result(self.arithmetic.len() - 1)
    }

    fn induction(&mut self, pos: usize, inner: Option<usize>, a: Upper, b: Upper) {
        if let (Upper::Last, Upper::Literal(k)) | (Upper::Literal(k), Upper::Last) = (a, b)
            && k > 1
            && !k.is_power_of_two()
            && self.stride.is_none()
        {
            self.stride = Some((pos, inner, k));
        }
    }

    // Cross just one pure, small scalar call boundary. Every accepted
    // statement must be representable both as a bound and as a register
    // operation in emit_scalar. No recursion, global loads, casts or effects.
    fn scalar_call(&mut self, pos: usize, callee: &Body, args: Vec<Upper>) -> Option<Upper> {
        let [block] = callee.blocks.as_slice() else {
            return None;
        };
        let Term::Return(result) = block.term else {
            return None;
        };
        if block.stmts.len() > 32
            || callee.locals.len() > 24
            || (0..callee.args).any(|arg| *callee.ty(arg) != Ty::USIZE)
        {
            return None;
        }
        let mut values = vec![None; callee.locals.len()];
        for (id, value) in args.into_iter().enumerate() {
            values[id] = Some(value);
        }
        for (i, inst) in block.stmts.iter().enumerate() {
            if matches!(inst.kind, Op::End(_)) {
                continue;
            }
            let Op::Set(dst, rv) = &inst.kind else {
                return None;
            };
            if !dst.path.is_empty() {
                return None;
            }
            let ty = callee.ty(dst.base);
            let bound = match rv {
                Rvalue::Constant(Constant::Int(n)) if matches!(ty, Ty::Int(_)) => {
                    Upper::Literal(*n)
                }
                Rvalue::Read(p) if p.path.is_empty() => values[p.base]?,
                Rvalue::Binary(op, a, b) if *ty == Ty::USIZE => {
                    let (x, y) = (values[*a]?, values[*b]?);
                    match op.as_str() {
                        // A masked or shifted value is no longer an exact
                        // induction. Leave shift checks in program order.
                        "&" => Upper::Ceiling(match y {
                            Upper::Literal(n) => n,
                            _ => u128::MAX,
                        }),
                        ">>" => Upper::Ceiling(u128::MAX),
                        "*" => {
                            self.induction(pos, Some(i), x, y);
                            self.combine("mul", x, y)
                        }
                        _ => self.combine(arithmetic(op)?, x, y),
                    }
                }
                _ => return None,
            };
            values[dst.base] = Some(bound);
        }
        values[result]
    }

    fn analyze(
        program: &Program,
        body: &Body,
        run: &BasicBlock,
        index: Local,
        limit: Local,
    ) -> Option<Self> {
        // Cap code growth. Unknown effects, indirect writes, early exits,
        // drop glue and callbacks are deliberately outside this proof.
        if run.stmts.len() > 96 {
            return None;
        }
        let mut writes = BTreeSet::new();
        for inst in &run.stmts {
            match &inst.kind {
                Op::Set(dst, _) if dst.path.is_empty() => {
                    writes.insert(dst.base);
                }
                Op::Set(dst, Rvalue::Read(_))
                    if matches!(dst.path.as_slice(), [Projection::Index(_)])
                        && (body.ty(dst.base).is_adt("Vec")
                            || matches!(body.ty(dst.base), Ty::Array(..)))
                        && scalar(&program.world.place_ty(body, dst)) => {}
                Op::End(_) | Op::Reserve(_) | Op::Release(_) | Op::Bounds(..) => {}
                _ => return None,
            }
        }
        if writes.contains(&limit) || writes.contains(&index) {
            return None;
        }
        let mut proof = Self::default();
        let mut upper = BTreeMap::from([(index, Upper::Last)]);
        let mut receivers = BTreeMap::new();
        let mut units = BTreeSet::new();
        for (pos, inst) in run.stmts.iter().enumerate() {
            let get = |id: &Local| {
                upper.get(id).copied().or_else(|| {
                    (!writes.contains(id) && *body.ty(*id) == Ty::USIZE)
                        .then_some(Upper::Invariant(*id))
                })
            };
            if let Op::Bounds(p, i) = &inst.kind {
                // Only load metadata from stable local headers, slice pairs
                // or fixed arrays. A borrowed Vec would require alias analysis.
                let stable = match p.path.as_slice() {
                    [] => body.ty(p.base).is_adt("Vec") || matches!(body.ty(p.base), Ty::Array(..)),
                    [Projection::Deref] => {
                        matches!(body.ty(p.base), Ty::Ref(_, t) if matches!(**t, Ty::Slice(_)))
                    }
                    _ => false,
                };
                if !stable || writes.contains(&p.base) {
                    return None;
                }
                proof.bounds.push((p.clone(), get(i)?));
            }
            let Op::Set(dst, rv) = &inst.kind else {
                continue;
            };
            if !dst.path.is_empty() {
                continue;
            }
            let ty = body.ty(dst.base);
            let previous = receivers.remove(&dst.base);
            units.remove(&dst.base);
            let bound = match rv {
                Rvalue::Borrow(true, p)
                    if p.path.is_empty()
                        && body.ty(p.base).is_adt("Vec")
                        && !writes.contains(&p.base) =>
                {
                    receivers.insert(dst.base, p.base);
                    None
                }
                // Fieldless variants such as None can be constructed just
                // as safely as scalars. Track the actual reaching definition
                // and emit the usual aggregate, including custom repr tags.
                Rvalue::Aggregate(Some(_), fields) if fields.is_empty() => {
                    units.insert(dst.base);
                    None
                }
                Rvalue::Builtin(Builtin::Push, args)
                    if scalar(body.ty(args[1])) || units.contains(&args[1]) =>
                {
                    if proof.push.is_some() {
                        return None;
                    }
                    proof.push = Some(*receivers.get(&args[0])?);
                    None
                }
                _ if !scalar(ty) || previous.is_some() => return None,
                Rvalue::Constant(Constant::Int(n)) if *ty == Ty::USIZE => Some(Upper::Literal(*n)),
                Rvalue::Read(p) if p.path.is_empty() => get(&p.base),
                Rvalue::Binary(op, _, _)
                    if op == "+"
                        && matches!(ty, Ty::Int(_))
                        && proof.sum.is_none()
                        && let Some(sum) =
                            Sum::find(body, run, pos, program.world.config.pointer_width) =>
                {
                    proof.sum = Some(sum);
                    proof.plain.insert(pos, "add");
                    None
                }
                Rvalue::Binary(op, a, b) if *ty == Ty::USIZE && arithmetic(op).is_some() => {
                    let code = arithmetic(op)?;
                    let (x, y) = (get(a)?, get(b)?);
                    if code == "mul" {
                        proof.induction(pos, None, x, y);
                    }
                    proof.plain.insert(pos, code);
                    Some(proof.combine(code, x, y))
                }
                Rvalue::Call(name, args) if *ty == Ty::USIZE => {
                    let callee = program.functions.get(name)?;
                    let params = args.iter().map(get).collect::<Option<Vec<_>>>()?;
                    Some(proof.scalar_call(pos, callee, params)?)
                }
                Rvalue::Read(_)
                | Rvalue::Constant(_)
                | Rvalue::Binary(..)
                | Rvalue::Builtin(Builtin::Convert | Builtin::Wrapping(_), _) => None,
                _ => return None,
            };
            upper.remove(&dst.base);
            if let Some(value) = bound {
                upper.insert(dst.base, value);
            }
        }
        (proof.push.is_some()
            || proof.sum.is_some()
            || !proof.bounds.is_empty()
            || !proof.arithmetic.is_empty())
        .then_some(proof)
    }
}

// A range whose only effect is appending the same all-zero variant. The
// ordinary (non-repr) enum lowering initializes every field and the tag to
// zero. No reads of the vector, projections or other assignments are allowed.
fn zero_run<'a>(
    program: &Program,
    body: &'a Body,
    run: &BasicBlock,
    index: Local,
) -> Option<&'a Ty> {
    let mut ops = run.stmts.iter().filter_map(|s| match &s.kind {
        Op::End(_) => None,
        op => Some(op),
    });
    let Op::Set(binding, Rvalue::Read(iter)) = ops.next()? else {
        return None;
    };
    let Op::Set(receiver, Rvalue::Borrow(true, _)) = ops.next()? else {
        return None;
    };
    let Op::Set(item, Rvalue::Aggregate(Some(0), fields)) = ops.next()? else {
        return None;
    };
    let Op::Set(_, Rvalue::Builtin(Builtin::Push, args)) = ops.next()? else {
        return None;
    };
    let ty = body.ty(item.base);
    (binding.path.is_empty()
        && iter == &Place::new(index)
        && fields.is_empty()
        && args.as_slice() == [receiver.base, item.base]
        && program.world.def(ty)?.0.repr.is_none()
        && ops.next().is_none())
    .then_some(ty)
}

impl Emitter<'_> {
    fn emit_scalar(
        &mut self,
        body: &Body,
        callee: &Body,
        args: &[Local],
        product: Option<(usize, &str)>,
    ) -> Result<String> {
        let block = &callee.blocks[0];
        let mut values = vec![String::new(); callee.locals.len()];
        for (id, arg) in args.iter().enumerate() {
            values[id] = self.load(body, *arg);
        }
        for (i, inst) in block.stmts.iter().enumerate() {
            let Op::Set(dst, rv) = &inst.kind else {
                continue;
            };
            if let Some((at, value)) = product
                && i == at
            {
                values[dst.base] = value.to_owned();
                continue;
            }
            values[dst.base] = match rv {
                Rvalue::Constant(Constant::Int(n)) => n.to_string(),
                Rvalue::Read(p) => values[p.base].clone(),
                Rvalue::Binary(op, a, b) => {
                    let (x, y) = (&values[*a], &values[*b]);
                    if let Some(instr) = arithmetic(op) {
                        self.reg(format!("{instr} {} {x}, {y}", self.word()))
                    } else {
                        self.arithmetic(&Ty::USIZE, op, x, y, inst.span)?
                    }
                }
                _ => unreachable!("validated scalar expression"),
            };
        }
        let Term::Return(id) = block.term else {
            unreachable!()
        };
        Ok(values.swap_remove(id))
    }

    fn upper(&mut self, body: &Body, bound: Upper, last: &str, results: &[String]) -> String {
        match bound {
            Upper::Invariant(id) => self.load(body, id),
            Upper::Last => last.to_owned(),
            Upper::Literal(n) => n.to_string(),
            Upper::Ceiling(n) => n.min(Int::USIZE.max(self.ptr_width())).to_string(),
            Upper::Result(i) => results[i].clone(),
        }
    }

    fn preflight(&mut self, body: &Body, proof: &Proof, index: Local, limit: Local) -> String {
        // Reached only after index < limit, so both subtractions fit.
        let word = self.word();
        let end = self.load(body, limit);
        let last = self.reg(format!("sub {word} {end}, 1"));
        let mut failed = "false".to_owned();
        let mut results = Vec::new();
        for &(op, a, b) in &proof.arithmetic {
            let x = self.upper(body, a, &last, &results);
            let y = self.upper(body, b, &last, &results);
            let (max, overflow) = self.overflow(word, "u", op, &x, &y);
            results.push(max);
            failed = self.reg(format!("or i1 {failed}, {overflow}"));
        }
        for (p, bound) in &proof.bounds {
            let max = self.upper(body, *bound, &last, &results);
            let len = self.sequence(body, p).1;
            let bad = self.reg(format!("icmp uge {word} {max}, {len}"));
            failed = self.reg(format!("or i1 {failed}, {bad}"));
        }
        if let Some(sum) = &proof.sum {
            // Unsigned differences give the exact distance to either limit
            // even for a negative initial accumulator. Budget every prefix
            // at the worst possible magnitude, rounded up to a power of two.
            let ptr = self.ptr_width();
            let ty = self.ty(&Ty::Int(sum.output));
            let acc = self.load(body, sum.acc);
            let start = self.load(body, index);
            let mut count = self.reg(format!("sub {word} {end}, {start}"));
            if sum.output.width(ptr) > ptr {
                count = self.reg(format!("zext {word} {count} to {ty}"));
            }
            let shift = sum.input.width(ptr) - u8::from(sum.input.signed);
            let high = self.reg(format!("sub {ty} {}, {acc}", sum.output.max(ptr)));
            let mut room = self.reg(format!("lshr {ty} {high}, {shift}"));
            if sum.input.signed {
                let low = self.reg(format!("sub {ty} {acc}, {}", sum.output.min_bits(ptr)));
                let lower = self.reg(format!("lshr {ty} {low}, {shift}"));
                let less = self.reg(format!("icmp ult {ty} {lower}, {room}"));
                room = self.reg(format!("select i1 {less}, {ty} {lower}, {ty} {room}"));
            }
            let bad = self.reg(format!("icmp ugt {ty} {count}, {room}"));
            failed = self.reg(format!("or i1 {failed}, {bad}"));
        }
        if let Some(id) = proof.push {
            let start = self.load(body, index);
            let count = self.reg(format!("sub {word} {end}, {start}"));
            let buf = self.load(body, id);
            let ty = self.ty(body.ty(id));
            let len = self.reg(format!("extractvalue {ty} {buf}, 1"));
            let cap = self.reg(format!("extractvalue {ty} {buf}, 2"));
            let spare = self.reg(format!("sub {word} {cap}, {len}"));
            let bad = self.reg(format!("icmp ugt {word} {count}, {spare}"));
            failed = self.reg(format!("or i1 {failed}, {bad}"));
        }
        failed
    }

    pub(super) fn version_loop(
        &mut self,
        body: &Body,
        header: BlockId,
        fallback_latches: &mut BTreeSet<BlockId>,
    ) -> Result<bool> {
        let head = &body.blocks[header];
        let Term::If(test, run_id, exit) = head.term else {
            return Ok(false);
        };
        let run = &body.blocks[run_id];
        let Term::Goto(step) = run.term else {
            return Ok(false);
        };
        let latch = &body.blocks[step];
        let [
            Instruction {
                kind: Op::Set(cond, Rvalue::Binary(cmp, index, limit)),
                ..
            },
        ] = head.stmts.as_slice()
        else {
            return Ok(false);
        };
        let [
            Instruction {
                kind: Op::Set(one, Rvalue::Constant(Constant::Int(1))),
                ..
            },
            Instruction {
                kind: Op::Set(dst, Rvalue::Binary(add, a, b)),
                ..
            },
        ] = latch.stmts.as_slice()
        else {
            return Ok(false);
        };
        if step <= header
            || !matches!(latch.term, Term::Goto(h) if h == header)
            || cmp != "<"
            || add != "+"
            || *body.ty(*index) != Ty::USIZE
            || cond != &Place::new(test)
            || one != &Place::new(*b)
            || dst != &Place::new(*index)
            || a != index
            || b == index
            || b == limit
        {
            return Ok(false);
        }
        let Some(proof) = Proof::analyze(self.program, body, run, *index, *limit) else {
            return Ok(false);
        };
        let more = self.load(body, test);
        self.line(format!(
            "  br i1 {more}, label %range{header}, label %bb{exit}"
        ));
        self.line(format!("range{header}:"));
        let failed = self.preflight(body, &proof, *index, *limit);
        let word = self.word();
        let product = proof.stride.map(|(pos, inner, k)| {
            let slot = self.scratch(word);
            let start = self.load(body, *index);
            // Modular even when preflight fails. The guard proves every
            // consumed product fits. The final, unused update may wrap.
            let initial = self.reg(format!("mul {word} {start}, {k}"));
            self.line(format!("  store {word} {initial}, ptr {slot}"));
            (pos, inner, k, slot)
        });
        self.line(format!(
            "  br i1 {failed}, label %bb{run_id}, label %fast{header}"
        ));
        self.line(format!("fast{header}:"));
        if let Some(id) = proof.push
            && let Some(item) = zero_run(self.program, body, run, *index)
        {
            // Capacity preflight proves the byte count fits. Fill all but
            // the final element, then emit the last iteration as usual so
            // the loop's outgoing locals keep their exact values.
            let end = self.load(body, *limit);
            let last = self.reg(format!("sub {word} {end}, 1"));
            let start = self.load(body, *index);
            let count = self.reg(format!("sub {word} {last}, {start}"));
            let bytes = self.reg(format!("mul {word} {count}, {}", self.stride(item)));
            let buf = self.load(body, id);
            let ty = self.ty(body.ty(id));
            let data = self.reg(format!("extractvalue {ty} {buf}, 0"));
            let len = self.reg(format!("extractvalue {ty} {buf}, 1"));
            let dst = self.reg(format!(
                "getelementptr {}, ptr {data}, {word} {len}",
                self.ty(item)
            ));
            self.zero_bytes(&dst, &bytes);
            let next = self.reg(format!("add {word} {len}, {count}"));
            let len_ptr = self.reg(format!("getelementptr {ty}, ptr %l{id}, i32 0, i32 1"));
            self.line(format!("  store {word} {next}, ptr {len_ptr}"));
            self.line(format!("  store {word} {last}, ptr %l{index}"));
        }
        let product = product.map(|(pos, inner, k, slot)| {
            let value = self.reg(format!("load {word}, ptr {slot}"));
            let next = self.reg(format!("add {word} {value}, {k}"));
            self.line(format!("  store {word} {next}, ptr {slot}"));
            (pos, inner, value)
        });
        for (pos, inst) in run.stmts.iter().enumerate() {
            self.debug_location(inst);
            let replacement = product.as_ref().filter(|p| p.0 == pos);
            match &inst.kind {
                Op::Bounds(..) => {}
                Op::Set(dst, Rvalue::Binary(_, a, b)) if proof.plain.contains_key(&pos) => {
                    let op = proof.plain[&pos];
                    let x = self.load(body, *a);
                    let y = self.load(body, *b);
                    let ty = body.ty(dst.base);
                    let value = match replacement {
                        Some((_, None, value)) => value.clone(),
                        _ => self.reg(format!("{op} {} {x}, {y}", self.ty(ty))),
                    };
                    self.store_place(body, dst, ty, &value);
                }
                Op::Set(dst, Rvalue::Call(name, args)) => {
                    let inner = replacement.and_then(|(_, i, v)| i.map(|n| (n, v.as_str())));
                    let value =
                        self.emit_scalar(body, &self.program.functions[name], args, inner)?;
                    self.store_place(body, dst, &Ty::USIZE, &value);
                }
                Op::Set(_, Rvalue::Builtin(Builtin::Push, args)) => {
                    let ptr = self.load(body, args[0]);
                    let len = self.reg(format!("load {{ ptr, {} }}, ptr {ptr}", self.word()));
                    let len = self.view(&len).1;
                    let t = body.ty(args[1]);
                    self.write_tail(
                        &ptr,
                        &format!("%l{}", args[1]),
                        t,
                        &self.stride(t),
                        "1",
                        &len,
                    );
                }
                _ => self.lower_instruction(body, inst)?,
            }
        }
        for inst in latch.stmts.iter().chain(&head.stmts) {
            self.instruction(body, inst)?;
        }
        let more = self.load(body, test);
        self.line(format!(
            "  br i1 {more}, label %fast{header}, label %bb{exit}"
        ));
        fallback_latches.insert(step);
        self.line(format!("slow{header}:"));
        self.instruction(body, &head.stmts[0])?;
        let more = self.load(body, test);
        self.line(format!(
            "  br i1 {more}, label %bb{run_id}, label %bb{exit}"
        ));
        Ok(true)
    }
}

// A reserve followed by a pure slice-to-vector copy can share a single
// checked bulk append. Match the entire data flow, including the original
// failure site. The shared source must outlive an exclusive destination.
pub(super) fn reserved_copy(body: &Body) -> Option<(&Ty, Span)> {
    let [entry, test, run, step, done] = body.blocks.as_slice() else {
        return None;
    };
    if body.args != 2 || body.drop_flags != 0 {
        return None;
    }
    let (Ty::Ref(true, dst), Ty::Ref(false, src)) = (body.ty(0), body.ty(1)) else {
        return None;
    };
    let Ty::Slice(item) = &**src else { return None };
    if !dst.is_adt("Vec")
        || dst.sequence_item()? != &**item
        || !scalar(item)
        || !matches!(entry.term, Term::Goto(1))
        || !matches!(run.term, Term::Goto(3))
        || !matches!(step.term, Term::Goto(1))
    {
        return None;
    }
    let (Term::If(cond, 2, 4), Term::Return(ret)) = (&test.term, &done.term) else {
        return None;
    };
    // Each temporary has one definition except for the index update.
    let mut seen = BTreeSet::from([0, 1]);
    let mut definitions = |block: &BasicBlock, repeat: Option<Local>| {
        let mut values = Vec::new();
        for inst in &block.stmts {
            match &inst.kind {
                Op::End(_) => {}
                Op::Set(p, rv)
                    if p.path.is_empty() && (Some(p.base) == repeat || seen.insert(p.base)) =>
                {
                    values.push((p.base, rv.clone(), inst.span))
                }
                _ => return None,
            }
        }
        Some(values)
    };
    use Rvalue::{Binary, Borrow, Len, Read};
    let init = definitions(entry, None)?;
    let [
        (recv, Borrow(true, d), _),
        (count, Len(s), _),
        (_, Rvalue::Builtin(Builtin::Reserve(false), args), span),
        (slice, Read(source), _),
        (index, Rvalue::Constant(Constant::Int(0)), _),
        (end, Len(view), _),
    ] = init.as_slice()
    else {
        return None;
    };
    let deref = |id| Place::new(id).project(Projection::Deref);
    if *d != deref(0)
        || *s != deref(1)
        || *args != [*recv, *count]
        || *source != Place::new(1)
        || *view != deref(*slice)
    {
        return None;
    }
    let head = definitions(test, None)?;
    let [(flag, Binary(lt, i, limit), _)] = head.as_slice() else {
        return None;
    };
    let copy = definitions(run, None)?;
    let [
        (at, Borrow(false, slot), _),
        (local, Read(reference), _),
        (target, Borrow(true, buffer), _),
        (value, Read(elem), _),
        (_, Rvalue::Builtin(Builtin::Push, push), _),
    ] = copy.as_slice()
    else {
        return None;
    };
    let latch = definitions(step, Some(*index))?;
    let [
        (one, Rvalue::Constant(Constant::Int(1)), _),
        (next, Binary(add, a, b), _),
    ] = latch.as_slice()
    else {
        return None;
    };
    let exit = definitions(done, None)?;
    let [(out, Rvalue::Constant(Constant::Unit), _)] = exit.as_slice() else {
        return None;
    };
    (cond == flag
        && lt == "<"
        && i == index
        && limit == end
        && *slot == deref(*slice).project(Projection::Index(*index))
        && *reference == Place::new(*at)
        && *buffer == *d
        && *elem == deref(*local)
        && *push == [*target, *value]
        && one != index
        && next == index
        && add == "+"
        && a == index
        && b == one
        && out == ret)
        .then_some((item.as_ref(), *span))
}
