//! Async state-machine analysis, cross-await liveness, and `Send`/`'static` inference.
//!
//! Every `async fn` compiles into a heap-allocated, **pinned** state-machine frame
//! (`{ ptr state, ptr vtable }`) whose address never moves after construction until
//! `vtable[0]` (`drop_fn`) drops any remaining live state and frees the frame.
//! Because frame locals stay at stable heap addresses across polls, intra-frame
//! borrows remain address-stable across `await` points; `borrowck` still enforces
//! ordinary loan conflicts, move safety, and `'static` bounds.
use crate::{
    World,
    mir::*,
    types::{FutureInfo, Ty},
};
use std::collections::{BTreeMap, BTreeSet};
use tep_frontend::{DResult, Diagnostic, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwaitPoint {
    /// Zero-based await index. The suspended/resume state ID is `id + 1`.
    pub id: usize,
    /// MIR basic block containing `Op::Set(dst, Rvalue::Await(fut_local))`.
    pub block: BlockId,
    /// Instruction index inside `body.blocks[block].stmts`.
    pub stmt_idx: usize,
    /// Local holding the child future consumed by this await.
    pub fut_local: Local,
    /// Destination place receiving the resolved value on `Ready`.
    pub dst: Place,
    /// Type produced when the awaited future resolves.
    pub output: Ty,
    /// Locals that may still be read or dropped after this await resumes.
    pub live_across: Vec<Local>,
    /// Source span of the `await` expression.
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct AsyncMachine {
    /// Canonical function symbol name in `Program::functions`.
    pub symbol: String,
    /// Resolved output type `T` of `async fn ... -> T` (not wrapped in `Future`).
    pub output: Ty,
    /// True iff the generated future is safe to send across threads.
    pub send: bool,
    /// True iff the generated future contains no non-`'static` borrows or types.
    pub static_: bool,
    /// Reachable await points in deterministic `(block, stmt_idx)` order.
    pub await_points: Vec<AwaitPoint>,
    /// Union of `live_across` across all reachable await points.
    pub cross_await_locals: BTreeSet<Local>,
    /// Subset of `cross_await_locals` whose types contain references.
    ///
    /// Intra-frame borrows remain address-stable because the frame is heap-allocated
    /// and pinned for its entire lifetime. Only external borrows at the
    /// input and output boundaries prevent a frame from being static.
    pub cross_await_borrows: BTreeSet<Local>,
    /// Drop-flag map matching `cleanup::elaborate`'s deterministic leaf traversal.
    pub drop_flags: BTreeMap<Place, usize>,
    /// Drop-flag indices belonging to parameters `0..body.args` (initialized before first poll).
    pub param_flags: Vec<usize>,
}

/// Returns `true` if `ty` represents a `Ty::Future`, `Future[T]`, or `LocalFuture[T]`.
pub fn is_future_ty(world: &World, ty: &Ty) -> bool {
    matches!(ty, Ty::Future(_))
        || matches!(
            ty,
            Ty::Adt(name, _)
                if matches!(
                    crate::concurrency::builtin_concurrency_adt(world, name),
                    Some("Future" | "LocalFuture")
                )
        )
}

/// Mirrors `cleanup::elaborate`'s deterministic leaf traversal to map each drop leaf
/// place to its runtime flag index.
pub fn collect_drop_flags(world: &World, body: &Body) -> BTreeMap<Place, usize> {
    let mut flags = BTreeMap::new();
    for (i, local) in body.locals.iter().enumerate() {
        world.leaves(Place::new(i), &local.ty, &mut flags);
    }
    flags
}

/// Backward may-liveness over elaborated or unelaborated MIR.
///
/// Unlike borrowck's loan-focused liveness, `Op::Destroy` keeps any local that still
/// requires dropping live across an await point so `Send`/`'static` analysis accounts
/// for every value stored inside the suspended frame.
fn live_after_each_stmt(world: &World, body: &Body) -> Vec<Vec<BTreeSet<Local>>> {
    let mut entries = vec![BTreeSet::<Local>::new(); body.blocks.len()];
    let mut after = vec![Vec::new(); body.blocks.len()];
    loop {
        let mut changed = false;
        for (id, block) in body.blocks.iter().enumerate().rev() {
            let mut live = BTreeSet::new();
            for succ in block.term.successors() {
                live.extend(entries[succ].iter().copied());
            }
            if let Term::If(cond, ..) | Term::Return(cond) = block.term {
                live.insert(cond);
            }
            let mut points = Vec::with_capacity(block.stmts.len());
            for inst in block.stmts.iter().rev() {
                points.push(live.clone());
                match &inst.kind {
                    Op::Flag(..) => {}
                    Op::Destroy(place, _) => {
                        if world.needs_drop(&world.place_ty(body, place)) {
                            live.extend(place.used());
                        }
                    }
                    Op::End(local) => {
                        live.remove(local);
                        if world.needs_drop(body.ty(*local)) {
                            live.insert(*local);
                        }
                    }
                    Op::Bounds(place, index) => {
                        live.extend(place.used());
                        live.insert(*index);
                    }
                    Op::Reserve(place) | Op::Release(place) => {
                        live.extend(place.used());
                    }
                    Op::Set(dst, value) => {
                        if dst.path.is_empty() {
                            live.remove(&dst.base);
                        }
                        match value {
                            Rvalue::Await(fut) => {
                                live.insert(*fut);
                            }
                            _ => live.extend(value.inputs()),
                        }
                        if !dst.path.is_empty() {
                            live.extend(dst.used());
                        }
                    }
                }
            }
            points.reverse();
            if entries[id] != live {
                entries[id] = live;
                changed = true;
            }
            after[id] = points;
        }
        if !changed {
            break;
        }
    }
    after
}

/// Analyze a checked `async fn` body and produce its state-machine metadata.
pub fn analyze(world: &World, body: &Body) -> AsyncMachine {
    let reachable = body.reachable();
    let after = live_after_each_stmt(world, body);
    let mut await_points = Vec::new();
    let mut cross_await_locals = BTreeSet::new();
    let mut cross_await_borrows = BTreeSet::new();

    for (block_id, block) in body.blocks.iter().enumerate() {
        if !reachable[block_id] {
            continue;
        }
        for (stmt_idx, inst) in block.stmts.iter().enumerate() {
            if let Op::Set(dst, Rvalue::Await(fut_local)) = &inst.kind {
                let mut live = after[block_id][stmt_idx].clone();
                if dst.path.is_empty() {
                    live.remove(&dst.base);
                }
                let live_across: Vec<Local> = live.into_iter().collect();
                for &local in &live_across {
                    cross_await_locals.insert(local);
                    if world.has_ref(body.ty(local)) {
                        cross_await_borrows.insert(local);
                    }
                }
                let id = await_points.len();
                await_points.push(AwaitPoint {
                    id,
                    block: block_id,
                    stmt_idx,
                    fut_local: *fut_local,
                    dst: dst.clone(),
                    output: world.place_ty(body, dst),
                    live_across,
                    span: inst.span,
                });
            }
        }
    }

    let output = world
        .functions
        .get(&body.name)
        .map(|sig| sig.output.clone())
        .unwrap_or(Ty::Unit);

    // Parameters live inside the heap frame before the first poll, cross-await locals
    // live inside the frame across suspension, and each awaited child future lives in
    // its child slot while suspended.
    let send = (0..body.args).all(|i| world.is_send(body.ty(i)))
        && cross_await_locals
            .iter()
            .all(|&l| world.is_send(body.ty(l)))
        && await_points
            .iter()
            .all(|ap| world.is_send(body.ty(ap.fut_local)))
        && world.is_send(&output);

    // An `async fn` cannot capture outer stack variables and its frame is heap-pinned
    // for its entire lifetime, so intra-frame borrows remain address-stable and `'static`.
    // External borrow boundaries (parameters and output) determine `'static`.
    let static_ = (0..body.args)
        .all(|i| world.is_static_ty(body.ty(i)) && !world.has_ref(body.ty(i)))
        && world.is_static_ty(&output)
        && !world.has_ref(&output);

    let drop_flags = collect_drop_flags(world, body);
    let param_flags = drop_flags
        .iter()
        .filter(|(place, _)| place.base < body.args)
        .map(|(_, &flag)| flag)
        .collect();

    AsyncMachine {
        symbol: body.name.clone(),
        output,
        send,
        static_,
        await_points,
        cross_await_locals,
        cross_await_borrows,
        drop_flags,
        param_flags,
    }
}

/// Infer `(send, static_)` for a single `async fn` body.
pub fn infer_future_traits(world: &World, body: &Body) -> (bool, bool) {
    let machine = analyze(world, body);
    (machine.send, machine.static_)
}

fn contains_future(ty: &Ty) -> bool {
    matches!(ty, Ty::Future(_)) || ty.children().into_iter().any(contains_future)
}

fn rewrite_future_ty(ty: &Ty, traits: &BTreeMap<String, (bool, bool)>) -> Ty {
    match ty {
        Ty::Future(info) => {
            let output = rewrite_future_ty(&info.output, traits);
            let (send, static_) = traits
                .get(&info.symbol)
                .copied()
                .unwrap_or((info.send, info.static_));
            Ty::Future(Box::new(FutureInfo {
                symbol: info.symbol.clone(),
                output,
                send,
                static_,
            }))
        }
        _ => ty.map(|child| rewrite_future_ty(child, traits)),
    }
}

fn apply_future_traits(program: &mut Program, traits: &BTreeMap<String, (bool, bool)>) {
    for body in program.functions.values_mut() {
        for local in &mut body.locals {
            if contains_future(&local.ty) {
                local.ty = rewrite_future_ty(&local.ty, traits);
            }
        }
        for subs in body.instances.values_mut() {
            for ty in subs.values_mut() {
                if contains_future(ty) {
                    *ty = rewrite_future_ty(ty, traits);
                }
            }
        }
    }
    for sig in program.world.functions.values_mut() {
        for ty in sig.args.iter_mut().chain([&mut sig.output]) {
            if contains_future(ty) {
                *ty = rewrite_future_ty(ty, traits);
            }
        }
        for ty in sig.params.values_mut() {
            if contains_future(ty) {
                *ty = rewrite_future_ty(ty, traits);
            }
        }
    }
    for def in program.world.defs.values_mut() {
        for field in &mut def.fields {
            if contains_future(&field.ty) {
                field.ty = rewrite_future_ty(&field.ty, traits);
            }
        }
        for variant in &mut def.variants {
            for ty in &mut variant.fields {
                if contains_future(ty) {
                    *ty = rewrite_future_ty(ty, traits);
                }
            }
        }
    }
}

/// Propagate `Send` and `'static` traits to a fixed point across all `async fn`
/// bodies, validate any `Send`/`'static` trait bounds involving `Ty::Future`, and
/// return the finalized state-machine metadata.
pub fn lower_async_functions(program: &mut Program) -> DResult<Vec<AsyncMachine>> {
    let async_names: Vec<String> = program
        .functions
        .keys()
        .filter(|name| {
            program
                .world
                .functions
                .get(*name)
                .is_some_and(|sig| sig.async_)
        })
        .cloned()
        .collect();
    if async_names.is_empty() {
        return Ok(vec![]);
    }

    let mut traits: BTreeMap<String, (bool, bool)> = async_names
        .iter()
        .map(|name| {
            let pair = infer_future_traits(&program.world, &program.functions[name]);
            (name.clone(), pair)
        })
        .collect();
    apply_future_traits(program, &traits);

    loop {
        let mut changed = false;
        for name in &async_names {
            let prev = traits[name];
            let (next_send, next_static) =
                infer_future_traits(&program.world, &program.functions[name]);
            let merged = (prev.0 && next_send, prev.1 && next_static);
            if merged != prev {
                traits.insert(name.clone(), merged);
                changed = true;
            }
        }
        if !changed {
            break;
        }
        apply_future_traits(program, &traits);
    }

    for body in program.functions.values() {
        for (&dst, subs) in &body.instances {
            let span = body.locals[dst].span;
            for (key, ty) in subs {
                let Some(bounds) = program.world.traits.bounds.get(key) else {
                    continue;
                };
                if bounds.contains("Send") && !program.world.satisfies(ty, "Send") {
                    return Err(Diagnostic::new(
                        "E0505",
                        span,
                        format!("'{ty}' cannot be sent across threads"),
                    ));
                }
                if bounds.contains("'static")
                    && (!program.world.is_static_ty(ty) || program.world.has_ref(ty))
                {
                    return Err(Diagnostic::new(
                        "E0411",
                        span,
                        format!("'{ty}' does not satisfy the 'static bound"),
                    ));
                }
            }
        }
    }

    // Validate BoxFuture, Spawn, and SpawnLocal against finalized FutureInfo traits.
    for body in program.functions.values() {
        let mut box_src: BTreeMap<Local, Local> = BTreeMap::new();
        for block in &body.blocks {
            for inst in &block.stmts {
                match &inst.kind {
                    Op::Set(dst, Rvalue::Builtin(Builtin::Async(AsyncOp::BoxFuture), args))
                        if args.len() == 1 =>
                    {
                        let src = args[0];
                        box_src.insert(dst.base, src);
                        if let Ty::Adt(n, _) = body.ty(dst.base)
                            && let Some(kind @ ("Future" | "LocalFuture")) =
                                crate::concurrency::builtin_concurrency_adt(&program.world, n)
                            && let Ty::Future(info) = body.ty(src)
                        {
                            if !info.static_ {
                                return Err(Diagnostic::new(
                                    "E0411",
                                    inst.span,
                                    format!(
                                        "'{}' does not satisfy the 'static bound",
                                        body.ty(src)
                                    ),
                                ));
                            }
                            if kind == "Future" && !info.send {
                                return Err(Diagnostic::new(
                                    "E0505",
                                    inst.span,
                                    format!("'{}' cannot be sent across threads", body.ty(src)),
                                ));
                            }
                        }
                    }
                    Op::Set(
                        _,
                        Rvalue::Builtin(
                            Builtin::Async(op @ (AsyncOp::Spawn | AsyncOp::SpawnLocal)),
                            args,
                        ),
                    ) if !args.is_empty() => {
                        let mut cur = args[args.len() - 1];
                        let mut seen = BTreeSet::new();
                        while let Some(&prev) = box_src.get(&cur)
                            && seen.insert(cur)
                        {
                            cur = prev;
                        }
                        if let Ty::Future(info) = body.ty(cur) {
                            if !info.static_ {
                                return Err(Diagnostic::new(
                                    "E0411",
                                    inst.span,
                                    format!(
                                        "'{}' does not satisfy the 'static bound",
                                        body.ty(cur)
                                    ),
                                ));
                            }
                            if matches!(op, AsyncOp::Spawn) && !info.send {
                                return Err(Diagnostic::new(
                                    "E0505",
                                    inst.span,
                                    format!("'{}' cannot be sent across threads", body.ty(cur)),
                                ));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(async_names
        .iter()
        .map(|name| analyze(&program.world, &program.functions[name]))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, resolve::Signature};
    use tep_frontend::Span;

    fn empty_sig(args: Vec<Ty>, output: Ty) -> Signature {
        Signature {
            args,
            output,
            span: Span::default(),
            unsafe_: false,
            async_: true,
            export: None,
            import: None,
            inputs: vec![],
            result_life: BTreeMap::new(),
            params: BTreeMap::new(),
        }
    }

    fn local(ty: Ty) -> LocalDecl {
        LocalDecl {
            name: None,
            ty,
            mutable: false,
            cursor: false,
            span: Span::default(),
        }
    }

    #[test]
    fn analyzes_cross_await_send_and_static() {
        let (module, errors) =
            tep_frontend::parser::frontend(&tep_frontend::Source::new(0, "t.tep", ""));
        assert!(errors.is_empty());
        let mut world = World::collect(
            module,
            Config {
                executable: false,
                ..Config::default()
            },
        )
        .unwrap();
        let fut_ty = Ty::Future(Box::new(FutureInfo {
            symbol: "inner".into(),
            output: Ty::I32,
            send: true,
            static_: true,
        }));
        world
            .functions
            .insert("outer".into(), empty_sig(vec![Ty::I32], Ty::I32));
        let body = Body {
            name: "outer".into(),
            args: 1,
            drop_flags: 0,
            instances: BTreeMap::new(),
            locals: vec![
                local(Ty::I32),
                local(Ty::string()),
                local(fut_ty),
                local(Ty::I32),
                local(Ty::I32),
            ],
            blocks: vec![BasicBlock {
                stmts: vec![
                    Instruction {
                        span: Span::default(),
                        kind: Op::Set(Place::new(1), Rvalue::Constant(Constant::Unit)),
                    },
                    Instruction {
                        span: Span::default(),
                        kind: Op::Set(Place::new(3), Rvalue::Await(2)),
                    },
                    Instruction {
                        span: Span::default(),
                        kind: Op::Set(Place::new(4), Rvalue::Binary("+".into(), 0, 3)),
                    },
                    Instruction {
                        span: Span::default(),
                        kind: Op::Destroy(Place::new(1), None),
                    },
                ],
                term: Term::Return(4),
            }],
        };
        let machine = analyze(&world, &body);
        assert_eq!(machine.await_points.len(), 1);
        assert!(machine.cross_await_locals.contains(&0));
        assert!(machine.cross_await_locals.contains(&1));
        assert!(!machine.cross_await_locals.contains(&3));
        assert!(machine.send);
        assert!(machine.static_);
    }

    #[test]
    fn distinguishes_frame_borrows_from_external_borrows() {
        let (module, errors) =
            tep_frontend::parser::frontend(&tep_frontend::Source::new(0, "t.tep", ""));
        assert!(errors.is_empty());
        let mut world = World::collect(
            module,
            Config {
                executable: false,
                ..Config::default()
            },
        )
        .unwrap();
        let fut_ty = Ty::Future(Box::new(FutureInfo {
            symbol: "inner".into(),
            output: Ty::I32,
            send: true,
            static_: true,
        }));
        world
            .functions
            .insert("borrowing".into(), empty_sig(vec![Ty::I32], Ty::I32));
        let body = Body {
            name: "borrowing".into(),
            args: 1,
            drop_flags: 0,
            instances: BTreeMap::new(),
            locals: vec![
                local(Ty::I32),
                local(Ty::I32.reference(false)),
                local(fut_ty),
                local(Ty::I32),
            ],
            blocks: vec![BasicBlock {
                stmts: vec![
                    Instruction {
                        span: Span::default(),
                        kind: Op::Set(Place::new(1), Rvalue::Borrow(false, Place::new(0))),
                    },
                    Instruction {
                        span: Span::default(),
                        kind: Op::Set(Place::new(3), Rvalue::Await(2)),
                    },
                    Instruction {
                        span: Span::default(),
                        kind: Op::Set(
                            Place::new(0),
                            Rvalue::Read(Place::new(1).project(Projection::Deref)),
                        ),
                    },
                ],
                term: Term::Return(0),
            }],
        };
        let machine = analyze(&world, &body);
        assert!(machine.cross_await_borrows.contains(&1));
        assert!(machine.static_);
        assert!(machine.send);

        // External reference parameter makes the generated future non-'static.
        let fut_ty2 = Ty::Future(Box::new(FutureInfo {
            symbol: "inner".into(),
            output: Ty::I32,
            send: true,
            static_: true,
        }));
        world.functions.insert(
            "borrowing_param".into(),
            empty_sig(vec![Ty::I32.reference(false)], Ty::I32),
        );
        let body2 = Body {
            name: "borrowing_param".into(),
            args: 1,
            drop_flags: 0,
            instances: BTreeMap::new(),
            locals: vec![
                local(Ty::I32.reference(false)),
                local(fut_ty2),
                local(Ty::I32),
            ],
            blocks: vec![BasicBlock {
                stmts: vec![Instruction {
                    span: Span::default(),
                    kind: Op::Set(Place::new(2), Rvalue::Await(1)),
                }],
                term: Term::Return(2),
            }],
        };
        let machine2 = analyze(&world, &body2);
        assert!(!machine2.static_);
        assert!(machine2.send);
    }

    #[test]
    fn propagates_not_send_through_awaited_future() {
        let (module, errors) =
            tep_frontend::parser::frontend(&tep_frontend::Source::new(0, "t.tep", ""));
        assert!(errors.is_empty());
        let mut world = World::collect(
            module,
            Config {
                executable: false,
                ..Config::default()
            },
        )
        .unwrap();
        let raw_ptr = Ty::Raw(false, Box::new(Ty::I32));
        let child_fut = Ty::Future(Box::new(FutureInfo {
            symbol: "child".into(),
            output: Ty::I32,
            send: true,
            static_: true,
        }));
        world
            .functions
            .insert("child".into(), empty_sig(vec![raw_ptr.clone()], Ty::I32));
        world
            .functions
            .insert("parent".into(), empty_sig(vec![], Ty::I32));
        let mut functions = BTreeMap::new();
        functions.insert(
            "child".into(),
            Body {
                name: "child".into(),
                args: 1,
                drop_flags: 0,
                instances: BTreeMap::new(),
                locals: vec![local(raw_ptr), local(Ty::I32)],
                blocks: vec![BasicBlock {
                    stmts: vec![Instruction {
                        span: Span::default(),
                        kind: Op::Set(Place::new(1), Rvalue::Constant(Constant::Int(1))),
                    }],
                    term: Term::Return(1),
                }],
            },
        );
        functions.insert(
            "parent".into(),
            Body {
                name: "parent".into(),
                args: 0,
                drop_flags: 0,
                instances: BTreeMap::new(),
                locals: vec![local(child_fut), local(Ty::I32)],
                blocks: vec![BasicBlock {
                    stmts: vec![
                        Instruction {
                            span: Span::default(),
                            kind: Op::Set(Place::new(0), Rvalue::Call("child".into(), vec![])),
                        },
                        Instruction {
                            span: Span::default(),
                            kind: Op::Set(Place::new(1), Rvalue::Await(0)),
                        },
                    ],
                    term: Term::Return(1),
                }],
            },
        );
        let mut program = Program {
            world,
            functions,
            warnings: vec![],
        };
        let machines = lower_async_functions(&mut program).unwrap();
        let child = machines.iter().find(|m| m.symbol == "child").unwrap();
        let parent = machines.iter().find(|m| m.symbol == "parent").unwrap();
        assert!(!child.send);
        assert!(!parent.send);
    }
}
