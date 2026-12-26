//! Parallel iterators (`.par_iter()`, `.par_iter_mut()`, `.par_into_iter()`,
//! `.par_chunks_mut()`) and `std.par` host intrinsics (`__par.*`).
//!
//! All parallel operations are gated on `Layer::Std` so `Layer::Core` and
//! freestanding builds remain completely independent of threads and runtime.
//! Parallel pipelines fuse into a single synthetic chunk-body function lifted
//! into `self.lifted` and invoked via `Builtin::Par(ParOp::ForRange)`.
use super::expr::arity;
use super::place::Storage;
use super::*;
use crate::concurrency::builtin_concurrency_adt;

// Mode tag bit layout shared with `tep_llvm::emit::par`.
const PAR_SRC_ITER: u128 = 0;
const PAR_SRC_ITER_MUT: u128 = 1;
const PAR_SRC_INTO_VEC: u128 = 2;
const PAR_SRC_INTO_VEC_OWNED: u128 = 3;
const PAR_SRC_INTO_ARR: u128 = 4;
const PAR_SRC_INTO_ARR_OWNED: u128 = 5;
const PAR_SRC_CHUNKS_MUT: u128 = 6;

const PAR_TERM_FOR_EACH: u128 = 0;
const PAR_TERM_SUM: u128 = 1;
const PAR_TERM_COUNT: u128 = 2;
const PAR_TERM_ANY: u128 = 3;
const PAR_TERM_ALL: u128 = 4;
const PAR_TERM_COLLECT: u128 = 5;
const PAR_TERM_FIND_ANY: u128 = 6;
const PAR_TERM_COMBINE: u128 = 7;

type ParStage<'a> = (&'a Name, &'a [(Option<Name>, Expr)]);

pub(super) struct ParChain<'a> {
    base: &'a Expr,
    steps: Vec<ParStage<'a>>,
}

struct CtxField {
    local: Local,
    ty: Ty,
}

#[derive(Clone)]
struct FoldSpec {
    init_idx: usize,
    init_ty: Ty,
    init_is_fn: bool,
    init_is_copy: bool,
    init_clone_key: Option<String>,
    op_idx: usize,
    op_ty: Ty,
    acc_ty: Ty,
    site: Span,
}

enum CmpKind {
    Primitive(bool), // true = min (<), false = max (>)
    Ord(String, bool),
}

enum TermSpec {
    ForEach {
        cb_idx: usize,
        cb_ty: Ty,
    },
    Sum {
        elem_ty: Ty,
        deref_item: bool,
    },
    Count,
    Any {
        cb_idx: usize,
        cb_ty: Ty,
    },
    All {
        cb_idx: usize,
        cb_ty: Ty,
    },
    Collect {
        item_ty: Ty,
    },
    FindAny {
        cb_idx: usize,
        cb_ty: Ty,
        by_index: bool,
        item_ty: Ty,
    },
    MinMax {
        cmp: CmpKind,
        by_index: bool,
        item_ty: Ty,
    },
    Reduce {
        op_idx: usize,
        op_ty: Ty,
        acc_ty: Ty,
    },
}

enum PipeStage {
    Map {
        cb_idx: usize,
        cb_ty: Ty,
        site: Span,
    },
    Filter {
        cb_idx: usize,
        cb_ty: Ty,
        site: Span,
    },
}

impl Checker<'_> {
    pub(super) fn par_chain<'e>(&self, mut e: &'e Expr) -> Option<ParChain<'e>> {
        let mut steps = vec![];
        while let ExprKind::Call(callee, args) = &e.kind
            && let ExprKind::Field(base, method) = &callee.kind
        {
            if !matches!(
                method.kind.as_str(),
                "par_iter"
                    | "par_iter_mut"
                    | "par_into_iter"
                    | "par_chunks_mut"
                    | "map"
                    | "filter"
                    | "fold"
                    | "for_each"
                    | "reduce"
                    | "sum"
                    | "collect"
                    | "any"
                    | "all"
                    | "find_any"
                    | "min"
                    | "max"
                    | "count"
            ) {
                return None;
            }
            steps.push((method, args.as_slice()));
            if matches!(
                method.kind.as_str(),
                "par_iter" | "par_iter_mut" | "par_into_iter" | "par_chunks_mut"
            ) {
                steps.reverse();
                return Some(ParChain { base, steps });
            }
            e = base;
        }
        None
    }

    pub(super) fn par_host_call(
        &mut self,
        method: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        self.world.require(Layer::Std, span, "std.par")?;
        if args.iter().any(|a| a.0.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "expected positional arguments",
            ));
        }
        let par_err = Ty::adt(&self.world.canonical("ParError", span), vec![]);
        match method {
            "pool_new" => {
                arity(args.len(), 1, span)?;
                let threads = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                let pool_ty = Ty::adt(&self.world.canonical("ParPool", span), vec![]);
                Ok(self.value(
                    Ty::result(pool_ty, par_err),
                    Rvalue::Builtin(Builtin::Par(ParOp::PoolNew), vec![threads]),
                    span,
                ))
            }
            "pool_threads" => {
                arity(args.len(), 1, span)?;
                let pool = self.expr(&args[0].1, None)?;
                self.expect_par_pool_ref(pool, span)?;
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Par(ParOp::PoolThreads), vec![pool]),
                    span,
                ))
            }
            "pool_shutdown" => {
                arity(args.len(), 1, span)?;
                let pool = self.expr(&args[0].1, None)?;
                self.expect_par_pool_val(pool, span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Par(ParOp::PoolShutdown), vec![pool]),
                    span,
                ))
            }
            "pool_install" => {
                arity(args.len(), 2, span)?;
                let pool = self.expr(&args[0].1, None)?;
                self.expect_par_pool_ref(pool, span)?;
                let f = self.expr(&args[1].1, None)?;
                let f_ty = self.inf.defaulted(&self.ty(f));
                let (_, ret_ty) = self.par_callable(&f_ty, 0, span)?;
                Ok(self.value(
                    ret_ty,
                    Rvalue::Builtin(Builtin::Par(ParOp::Join2), vec![pool, f]),
                    span,
                ))
            }
            "pool_join" => {
                arity(args.len(), 3, span)?;
                let pool = self.expr(&args[0].1, None)?;
                self.expect_par_pool_ref(pool, span)?;
                let (f, g, out_ty) = self.check_par_join_pair(&args[1].1, &args[2].1, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Par(ParOp::Join2), vec![pool, f, g]),
                    span,
                ))
            }
            "join" => {
                arity(args.len(), 2, span)?;
                let (f, g, out_ty) = self.check_par_join_pair(&args[0].1, &args[1].1, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Par(ParOp::Join2), vec![f, g]),
                    span,
                ))
            }
            "for_each_range" => {
                arity(args.len(), 3, span)?;
                let start = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                let end = self.expr(&args[1].1, Some(&Ty::USIZE))?;
                let f = self.par_sync_callback(&args[2].1, vec![Ty::USIZE], Ty::Unit, "body")?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Par(ParOp::ForRange), vec![start, end, f]),
                    span,
                ))
            }
            "chunks_mut" => {
                arity(args.len(), 3, span)?;
                let items = self.expr(&args[0].1, None)?;
                let elem = self.expect_mut_slice(items, args[0].1.span)?;
                self.check_par_send(&elem, args[0].1.span, "chunks_mut element")?;
                let chunk_size = self.expr(&args[1].1, Some(&Ty::USIZE))?;
                let chunk_ty = Ty::Slice(Box::new(elem)).reference(true);
                let f = self.par_sync_callback(&args[2].1, vec![chunk_ty], Ty::Unit, "body")?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Par(ParOp::ChunksMut), vec![items, chunk_size, f]),
                    span,
                ))
            }
            "sort" => {
                arity(args.len(), 1, span)?;
                let items = self.expr(&args[0].1, None)?;
                let elem = self.expect_mut_slice(items, args[0].1.span)?;
                self.check_par_send(&elem, args[0].1.span, "sort element")?;
                if matches!(elem, Ty::Param(_)) {
                    if !self.world.satisfies(&elem, "Ord") {
                        return Err(Diagnostic::new(
                            "E0501",
                            args[0].1.span,
                            format!("'{elem}' must implement Ord for parallel sort"),
                        ));
                    }
                    return Ok(self.value(
                        Ty::Unit,
                        Rvalue::Builtin(Builtin::Par(ParOp::Sort), vec![items]),
                        span,
                    ));
                }
                let elem_d = self.inf.defaulted(&elem);
                let _ = self.inf.unify(&elem, &elem_d, args[0].1.span);
                let mut sort_args = vec![items];
                if let Some(key) =
                    self.world
                        .resolve_method_for_ty(&elem_d, "less", Some("Ord"), span)?
                {
                    // Only the prelude's built-in integer order is identical
                    // to a primitive comparison. Carry custom methods through.
                    if !matches!(elem_d, Ty::Int(_)) || !self.world.builtin_methods.contains(&key) {
                        let r = elem_d.clone().reference(false);
                        let fn_ty = Ty::Fn(vec![r.clone(), r], Box::new(Ty::Bool));
                        let cmp_fn = self.value(fn_ty, Rvalue::Function(key), span);
                        sort_args.push(cmp_fn);
                    }
                } else if !elem_d.numeric() && elem_d != Ty::Char {
                    return Err(Diagnostic::new(
                        "E0501",
                        args[0].1.span,
                        format!("'{elem_d}' must implement Ord for parallel sort"),
                    ));
                }
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Par(ParOp::Sort), sort_args),
                    span,
                ))
            }
            "sort_by" => {
                arity(args.len(), 2, span)?;
                let items = self.expr(&args[0].1, None)?;
                let elem = self.expect_mut_slice(items, args[0].1.span)?;
                self.check_par_send(&elem, args[0].1.span, "sort_by element")?;
                let r = elem.reference(false);
                let less =
                    self.par_sync_callback(&args[1].1, vec![r.clone(), r], Ty::Bool, "comparator")?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Par(ParOp::SortBy), vec![items, less]),
                    span,
                ))
            }
            _ => Err(unknown(method, span)),
        }
    }

    fn check_par_join_pair(
        &mut self,
        f_expr: &Expr,
        g_expr: &Expr,
        span: Span,
    ) -> DResult<(Local, Local, Ty)> {
        let f = self.expr(f_expr, None)?;
        let g = self.expr(g_expr, None)?;
        let f_ty = self.inf.defaulted(&self.ty(f));
        let g_ty = self.inf.defaulted(&self.ty(g));
        let (_, a_ty) = self.par_callable(&f_ty, 0, f_expr.span)?;
        let (_, b_ty) = self.par_callable(&g_ty, 0, g_expr.span)?;
        self.check_par_send(&f_ty, f_expr.span, "parallel join closure")?;
        self.check_par_send(&g_ty, g_expr.span, "parallel join closure")?;
        self.check_par_send(&a_ty, f_expr.span, "parallel join return value")?;
        self.check_par_send(&b_ty, g_expr.span, "parallel join return value")?;
        if self.world.has_ref(&a_ty) || self.world.has_ref(&b_ty) {
            return Err(Diagnostic::new(
                "E0411",
                span,
                "parallel join return value cannot contain a borrow",
            )
            .help("return owned values from parallel join branches"));
        }
        Ok((f, g, Ty::Tuple(vec![a_ty, b_ty])))
    }

    fn expect_par_pool_ref(&self, id: Local, span: Span) -> DResult<()> {
        let ty = self.ty(id);
        let Ty::Ref(_, inner) = &ty else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '&ParPool', found '{ty}'"),
            ));
        };
        let Ty::Adt(name, _) = inner.as_ref() else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '&ParPool', found '{ty}'"),
            ));
        };
        if builtin_concurrency_adt(self.world, name) != Some("ParPool") {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '&ParPool', found '{ty}'"),
            ));
        }
        Ok(())
    }

    fn expect_par_pool_val(&self, id: Local, span: Span) -> DResult<()> {
        let ty = self.ty(id);
        let Ty::Adt(name, _) = &ty else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected 'ParPool', found '{ty}'"),
            ));
        };
        if builtin_concurrency_adt(self.world, name) != Some("ParPool") {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected 'ParPool', found '{ty}'"),
            ));
        }
        Ok(())
    }

    fn expect_mut_slice(&self, id: Local, span: Span) -> DResult<Ty> {
        let ty = self.ty(id);
        match ty {
            Ty::Ref(true, inner) => match *inner {
                Ty::Slice(elem) => Ok(*elem),
                other => Err(Diagnostic::new(
                    "E0301",
                    span,
                    format!("expected '&mut [T]', found '&mut {other}'"),
                )),
            },
            other => Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '&mut [T]', found '{other}'"),
            )),
        }
    }

    fn check_par_send(&self, ty: &Ty, span: Span, what: &str) -> DResult<()> {
        let resolved = self.inf.defaulted(ty);
        if matches!(resolved, Ty::Var(_)) {
            return Ok(());
        }
        if !self.world.is_send(&resolved) {
            return Err(Diagnostic::new(
                "E0505",
                span,
                format!("{what} of type '{resolved}' cannot be sent across threads"),
            ));
        }
        Ok(())
    }

    fn check_par_sync(&self, ty: &Ty, span: Span, what: &str) -> DResult<()> {
        let resolved = self.inf.defaulted(ty);
        if matches!(resolved, Ty::Var(_)) {
            return Ok(());
        }
        if !self.world.is_sync(&resolved) {
            return Err(Diagnostic::new(
                "E0505",
                span,
                format!("{what} of type '{resolved}' cannot be shared across threads"),
            ));
        }
        Ok(())
    }

    fn par_callable(&self, ty: &Ty, want_args: usize, span: Span) -> DResult<(&'static str, Ty)> {
        match ty {
            Ty::Fn(inputs, out) => {
                arity(inputs.len(), want_args, span)?;
                Ok(("Fn", (**out).clone()))
            }
            Ty::Closure(env) => {
                let Ty::Fn(inputs, out) = &env.signature else {
                    return Err(Diagnostic::new(
                        "E0303",
                        span,
                        format!("value of type '{ty}' is not callable"),
                    ));
                };
                arity(inputs.len(), want_args, span)?;
                Ok((env.capability(), (**out).clone()))
            }
            Ty::Param(id) if self.world.traits.callables.contains_key(id) => {
                let (cap, sig) = &self.world.traits.callables[id];
                let Ty::Fn(inputs, out) = sig else {
                    return Err(Diagnostic::new(
                        "E0303",
                        span,
                        format!("value of type '{ty}' is not callable"),
                    ));
                };
                arity(inputs.len(), want_args, span)?;
                let mode = match cap.as_str() {
                    "Fn" => "Fn",
                    "FnMut" => "FnMut",
                    _ => "FnOnce",
                };
                Ok((mode, (**out).clone()))
            }
            _ => Err(Diagnostic::new(
                "E0303",
                span,
                format!("value of type '{ty}' is not callable"),
            )),
        }
    }

    fn par_sync_callback(
        &mut self,
        e: &Expr,
        inputs: Vec<Ty>,
        result: Ty,
        what: &str,
    ) -> DResult<Local> {
        let signature = Ty::Fn(inputs, Box::new(result));
        let id = if let ExprKind::Closure(m, params, body) = &e.kind {
            self.closure_with_capture_policy(*m, params, body, Some(&signature), e.span, true)?
        } else {
            self.expr(e, None)?
        };
        let raw_ty = self.ty(id);
        let (mode, actual) = self.call_signature(&raw_ty, e.span)?;
        if mode != "Fn" {
            return Err(Diagnostic::new(
                "E0501",
                e.span,
                format!(
                    "parallel {what} must satisfy Fn (cannot mutate or consume captures), closure requires {mode}"
                ),
            ));
        }
        self.inf.unify(&signature, &actual, e.span)?;
        self.check_par_sync(&raw_ty, e.span, what)?;
        Ok(id)
    }

    pub(super) fn par_pipeline(&mut self, chain: ParChain<'_>, span: Span) -> DResult<Local> {
        self.world.require(Layer::Std, span, "parallel iterators")?;
        let (start, start_args) = chain.steps[0];
        if start_args.iter().any(|a| a.0.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                start.span,
                "expected positional arguments",
            ));
        }
        let zero = self.constant(Ty::USIZE, Constant::Int(0), span);
        let mut ctx_fields: Vec<CtxField> = vec![];
        let mut push_ctx = |local: Local, ty: Ty| -> usize {
            let idx = ctx_fields.len();
            ctx_fields.push(CtxField { local, ty });
            idx
        };

        // 1. Evaluate source and determine element type + source mode.
        let (src_local, src_kind, elem_ty, chunk_size_local, reborrow_place) =
            match start.kind.as_str() {
                "par_iter" => {
                    arity(start_args.len(), 0, start.span)?;
                    let s = self.storage(chain.base, true)?.auto(span)?;
                    let Some(elem) = s.ty.sequence_item().cloned() else {
                        return Err(Diagnostic::new(
                            "E0501",
                            start.span,
                            "par_iter requires an array, slice, or Vec",
                        ));
                    };
                    let elem_d = self.inf.defaulted(&elem);
                    let _ = self.inf.unify(&elem, &elem_d, start.span);
                    self.check_par_sync(&elem_d, start.span, "par_iter element")?;
                    let place_copy = s.place.clone();
                    let slice = self.value(
                        Ty::Slice(Box::new(elem_d.clone())).reference(false),
                        Rvalue::Slice(false, s.place, None),
                        start.span,
                    );
                    (slice, PAR_SRC_ITER, elem_d, zero, Some((place_copy, false)))
                }
                "par_iter_mut" | "par_chunks_mut" => {
                    let is_chunks = start.kind == "par_chunks_mut";
                    arity(start_args.len(), usize::from(is_chunks), start.span)?;
                    let s = self.storage(chain.base, true)?.auto(span)?;
                    let Some(elem) = s.ty.sequence_item().cloned() else {
                        return Err(Diagnostic::new(
                            "E0501",
                            start.span,
                            format!("{} requires an array, slice, or Vec", start.kind),
                        ));
                    };
                    if !s.writable {
                        return Err(Diagnostic::new(
                            "E0401",
                            start.span,
                            "cannot mutably borrow an immutable value",
                        ));
                    }
                    let elem_d = self.inf.defaulted(&elem);
                    let _ = self.inf.unify(&elem, &elem_d, start.span);
                    self.check_par_send(&elem_d, start.span, "mutable parallel element")?;
                    let chunk_sz = if is_chunks {
                        self.expr(&start_args[0].1, Some(&Ty::USIZE))?
                    } else {
                        zero
                    };
                    let place_copy = s.place.clone();
                    let slice = self.value(
                        Ty::Slice(Box::new(elem_d.clone())).reference(true),
                        Rvalue::Slice(true, s.place, None),
                        start.span,
                    );
                    let kind = if is_chunks {
                        PAR_SRC_CHUNKS_MUT
                    } else {
                        PAR_SRC_ITER_MUT
                    };
                    (slice, kind, elem_d, chunk_sz, Some((place_copy, true)))
                }
                "par_into_iter" => {
                    arity(start_args.len(), 0, start.span)?;
                    let src = self.expr(chain.base, None)?;
                    let raw_ty = self.ty(src);
                    let src_ty = self.inf.defaulted(&raw_ty);
                    let _ = self.inf.unify(&raw_ty, &src_ty, start.span);
                    let (is_vec, elem) = if src_ty.is_adt("Vec") {
                        (true, src_ty.sequence_item().unwrap().clone())
                    } else if matches!(src_ty, Ty::Array(..)) {
                        (false, src_ty.sequence_item().unwrap().clone())
                    } else {
                        return Err(Diagnostic::new(
                            "E0501",
                            start.span,
                            "par_into_iter requires an array or Vec",
                        ));
                    };
                    let elem_d = self.inf.defaulted(&elem);
                    let _ = self.inf.unify(&elem, &elem_d, start.span);
                    self.check_par_send(&elem_d, start.span, "par_into_iter element")?;
                    let is_copy = self.world.copy(&elem_d);
                    let kind = match (is_vec, is_copy) {
                        (true, true) => PAR_SRC_INTO_VEC,
                        (true, false) => PAR_SRC_INTO_VEC_OWNED,
                        (false, true) => PAR_SRC_INTO_ARR,
                        (false, false) => PAR_SRC_INTO_ARR_OWNED,
                    };
                    (src, kind, elem_d, zero, None)
                }
                _ => unreachable!(),
            };

        let mut item_ty = match src_kind {
            PAR_SRC_ITER => elem_ty.clone().reference(false),
            PAR_SRC_ITER_MUT => elem_ty.clone().reference(true),
            PAR_SRC_CHUNKS_MUT => Ty::Slice(Box::new(elem_ty.clone())).reference(true),
            _ => elem_ty.clone(),
        };
        let mut item_is_direct_ref = matches!(src_kind, PAR_SRC_ITER | PAR_SRC_ITER_MUT);

        // 2. Parse adapter and terminal stages.
        let mut pre_stages: Vec<PipeStage> = vec![];
        let mut fold_spec: Option<FoldSpec> = None;
        let mut post_stages: Vec<PipeStage> = vec![];
        let mut term_spec: Option<TermSpec> = None;
        let mut term_kind = PAR_TERM_FOR_EACH;
        let mut reduce_fallback_init: Option<(Local, Ty, bool)> = None;
        let mut post_index_wrap: Option<(bool, Ty)> = None; // (mutable_ref, elem_ty)

        let steps = &chain.steps[1..];
        if steps.is_empty() {
            return Err(Diagnostic::new(
                "E0501",
                span,
                "consume a parallel iterator with a terminal operation (sum, collect, for_each, reduce, fold, count, any, all, find_any, min, or max)",
            ));
        }

        for (step_i, &(method, args)) in steps.iter().enumerate() {
            let site = method.span;
            let op = method.kind.as_str();
            let is_last = step_i + 1 == steps.len();
            if term_spec.is_some() || args.iter().any(|a| a.0.is_some()) {
                return Err(Diagnostic::new(
                    "E0301",
                    site,
                    "invalid parallel iterator chain",
                ));
            }
            arity(
                args.len(),
                match op {
                    "count" | "sum" | "min" | "max" | "collect" => 0,
                    "reduce" | "fold" => 2,
                    _ => 1,
                },
                site,
            )?;

            match op {
                "map" => {
                    let out = self.inf.fresh(Class::Any, site);
                    let cb = self.par_sync_callback(
                        &args[0].1,
                        vec![item_ty.clone()],
                        out.clone(),
                        "map closure",
                    )?;
                    let cb_ty = self.ty(cb);
                    let out_ty = self.inf.defaulted(&out);
                    let _ = self.inf.unify(&out, &out_ty, site);
                    let cb_idx = push_ctx(cb, cb_ty.clone());
                    let stage = PipeStage::Map {
                        cb_idx,
                        cb_ty,
                        site,
                    };
                    if fold_spec.is_some() {
                        post_stages.push(stage);
                    } else {
                        pre_stages.push(stage);
                    }
                    item_ty = out_ty;
                    item_is_direct_ref = false;
                }
                "filter" => {
                    let pred_in = item_ty.clone().reference(false);
                    let cb =
                        self.par_sync_callback(&args[0].1, vec![pred_in], Ty::Bool, "filter")?;
                    let cb_ty = self.ty(cb);
                    let cb_idx = push_ctx(cb, cb_ty.clone());
                    let stage = PipeStage::Filter {
                        cb_idx,
                        cb_ty,
                        site,
                    };
                    if fold_spec.is_some() {
                        post_stages.push(stage);
                    } else {
                        pre_stages.push(stage);
                    }
                }
                "fold" => {
                    if fold_spec.is_some() {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            "cannot chain fold() directly after another fold()",
                        ));
                    }
                    if is_last {
                        // Standalone fold(init, op): valid when accumulator matches item type.
                        let (init_local, init_ty, init_is_fn) = self.eval_par_init(&args[0].1)?;
                        if self.inf.unify(&init_ty, &item_ty, site).is_err() {
                            return Err(Diagnostic::new(
                                "E0501",
                                site,
                                "standalone fold requires matching accumulator and item types; chain .reduce(...), .sum(), or .collect() after .fold(...)",
                            ));
                        }
                        let acc_ty = self.inf.defaulted(&init_ty);
                        let _ = self.inf.unify(&init_ty, &acc_ty, args[0].1.span);
                        if self.world.has_ref(&acc_ty) {
                            return Err(Diagnostic::new(
                                "E0411",
                                args[0].1.span,
                                "parallel fold accumulator cannot contain a borrow",
                            ));
                        }
                        self.check_par_send(&acc_ty, args[0].1.span, "fold accumulator")?;
                        let op_cb = self.par_sync_callback(
                            &args[1].1,
                            vec![acc_ty.clone(), acc_ty.clone()],
                            acc_ty.clone(),
                            "fold reducer",
                        )?;
                        let op_ty = self.ty(op_cb);
                        let op_idx = push_ctx(op_cb, op_ty.clone());
                        reduce_fallback_init = Some((init_local, acc_ty.clone(), init_is_fn));
                        term_kind = PAR_TERM_COMBINE;
                        term_spec = Some(TermSpec::Reduce {
                            op_idx,
                            op_ty,
                            acc_ty,
                        });
                    } else {
                        let (init_local, init_ty, init_is_fn) = self.eval_par_init(&args[0].1)?;
                        let acc_ty = self.inf.defaulted(&init_ty);
                        let _ = self.inf.unify(&init_ty, &acc_ty, args[0].1.span);
                        if self.world.has_ref(&acc_ty) {
                            return Err(Diagnostic::new(
                                "E0411",
                                args[0].1.span,
                                "parallel fold accumulator cannot contain a borrow",
                            ));
                        }
                        self.check_par_send(&acc_ty, args[0].1.span, "fold accumulator")?;
                        let (init_is_copy, init_clone_key) = if init_is_fn {
                            (false, None)
                        } else if self.world.copy(&acc_ty) {
                            (true, None)
                        } else if self.world.satisfies(&acc_ty, "Clone") {
                            self.check_par_sync(&acc_ty, args[0].1.span, "fold initial value")?;
                            let key = self.resolve_method_for_ty(
                                &acc_ty,
                                "clone",
                                Some("Clone"),
                                args[0].1.span,
                            )?;
                            (false, Some(key))
                        } else {
                            return Err(Diagnostic::new(
                                "E0501",
                                args[0].1.span,
                                format!(
                                    "fold initial value of type '{acc_ty}' must be Copy, Clone + Sync, or an initializer closure || ..."
                                ),
                            ));
                        };
                        let init_local_ty = self.ty(init_local);
                        let init_idx = push_ctx(init_local, init_local_ty);
                        let op_cb = self.par_sync_callback(
                            &args[1].1,
                            vec![acc_ty.clone(), item_ty.clone()],
                            acc_ty.clone(),
                            "fold closure",
                        )?;
                        let op_ty = self.ty(op_cb);
                        let op_idx = push_ctx(op_cb, op_ty.clone());
                        fold_spec = Some(FoldSpec {
                            init_idx,
                            init_ty: acc_ty.clone(),
                            init_is_fn,
                            init_is_copy,
                            init_clone_key,
                            op_idx,
                            op_ty,
                            acc_ty: acc_ty.clone(),
                            site,
                        });
                        item_ty = acc_ty;
                        item_is_direct_ref = false;
                    }
                }
                "for_each" => {
                    let cb = self.par_sync_callback(
                        &args[0].1,
                        vec![item_ty.clone()],
                        Ty::Unit,
                        "for_each closure",
                    )?;
                    let cb_ty = self.ty(cb);
                    let cb_idx = push_ctx(cb, cb_ty.clone());
                    term_kind = PAR_TERM_FOR_EACH;
                    term_spec = Some(TermSpec::ForEach { cb_idx, cb_ty });
                }
                "count" => {
                    term_kind = PAR_TERM_COUNT;
                    term_spec = Some(TermSpec::Count);
                }
                "sum" => {
                    let (sum_ty, deref_item) = match &item_ty {
                        Ty::Ref(_, inner) if self.inf.defaulted(inner).numeric() => {
                            let d = self.inf.defaulted(inner);
                            self.inf.unify(inner, &d, site)?;
                            (d, true)
                        }
                        other => {
                            let d = self.inf.defaulted(other);
                            if !d.numeric() {
                                return Err(Diagnostic::new(
                                    "E0301",
                                    site,
                                    "parallel sum requires numeric items",
                                ));
                            }
                            self.inf.unify(other, &d, site)?;
                            (d, false)
                        }
                    };
                    term_kind = PAR_TERM_SUM;
                    term_spec = Some(TermSpec::Sum {
                        elem_ty: sum_ty,
                        deref_item,
                    });
                }
                "any" | "all" => {
                    let cb =
                        self.par_sync_callback(&args[0].1, vec![item_ty.clone()], Ty::Bool, op)?;
                    let cb_ty = self.ty(cb);
                    let cb_idx = push_ctx(cb, cb_ty.clone());
                    if op == "any" {
                        term_kind = PAR_TERM_ANY;
                        term_spec = Some(TermSpec::Any { cb_idx, cb_ty });
                    } else {
                        term_kind = PAR_TERM_ALL;
                        term_spec = Some(TermSpec::All { cb_idx, cb_ty });
                    }
                }
                "collect" => {
                    let resolved = self.inf.defaulted(&item_ty);
                    let _ = self.inf.unify(&item_ty, &resolved, site);
                    if self.world.has_ref(&resolved) {
                        return Err(Diagnostic::new(
                            "E0411",
                            site,
                            format!(
                                "cannot collect borrowed items of type '{resolved}' across parallel workers"
                            ),
                        )
                        .help("map elements to owned values before calling .collect()"));
                    }
                    self.check_par_send(&resolved, site, "collect element")?;
                    term_kind = PAR_TERM_COLLECT;
                    term_spec = Some(TermSpec::Collect { item_ty: resolved });
                }
                "find_any" => {
                    let pred_in = item_ty.clone().reference(false);
                    let cb =
                        self.par_sync_callback(&args[0].1, vec![pred_in], Ty::Bool, "find_any")?;
                    let cb_ty = self.ty(cb);
                    let cb_idx = push_ctx(cb, cb_ty.clone());
                    let resolved = self.inf.defaulted(&item_ty);
                    let _ = self.inf.unify(&item_ty, &resolved, site);
                    let by_index = if self.world.has_ref(&resolved) {
                        if item_is_direct_ref && fold_spec.is_none() {
                            post_index_wrap = Some((src_kind == PAR_SRC_ITER_MUT, elem_ty.clone()));
                            true
                        } else {
                            return Err(Diagnostic::new(
                                "E0411",
                                site,
                                format!("find_any cannot return borrowed type '{resolved}'"),
                            )
                            .help("map elements to owned values before calling .find_any()"));
                        }
                    } else {
                        self.check_par_send(&resolved, site, "find_any result")?;
                        false
                    };
                    term_kind = PAR_TERM_FIND_ANY;
                    term_spec = Some(TermSpec::FindAny {
                        cb_idx,
                        cb_ty,
                        by_index,
                        item_ty: resolved,
                    });
                }
                "min" | "max" => {
                    let is_min = op == "min";
                    let resolved = self.inf.defaulted(&item_ty);
                    let _ = self.inf.unify(&item_ty, &resolved, site);
                    let (by_index, cmp_target) = if self.world.has_ref(&resolved) {
                        if item_is_direct_ref && fold_spec.is_none() {
                            if let Ty::Ref(m, inner) = &resolved {
                                let d = self.inf.defaulted(inner);
                                self.inf.unify(inner, &d, site)?;
                                post_index_wrap = Some((*m, elem_ty.clone()));
                                (true, d)
                            } else {
                                return Err(Diagnostic::new(
                                    "E0411",
                                    site,
                                    format!("{op} cannot return borrowed type '{resolved}'"),
                                ));
                            }
                        } else {
                            return Err(Diagnostic::new(
                                "E0411",
                                site,
                                format!("{op} cannot return borrowed type '{resolved}'"),
                            )
                            .help("map elements to owned values before calling min()/max()"));
                        }
                    } else {
                        self.check_par_send(&resolved, site, "min/max element")?;
                        (false, resolved)
                    };
                    let cmp = if cmp_target.numeric() || cmp_target == Ty::Char {
                        CmpKind::Primitive(is_min)
                    } else if self.world.satisfies(&cmp_target, "Ord") {
                        let key =
                            self.resolve_method_for_ty(&cmp_target, "less", Some("Ord"), site)?;
                        CmpKind::Ord(key, is_min)
                    } else {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!(
                                "{op} requires numeric, char, or Ord items, found '{cmp_target}'"
                            ),
                        ));
                    };
                    term_kind = PAR_TERM_COMBINE;
                    term_spec = Some(TermSpec::MinMax {
                        cmp,
                        by_index,
                        item_ty: cmp_target,
                    });
                }
                "reduce" => {
                    let (init_local, init_ty, init_is_fn) = self.eval_par_init(&args[0].1)?;
                    self.inf.unify(&init_ty, &item_ty, site)?;
                    let acc_ty = self.inf.defaulted(&init_ty);
                    let _ = self.inf.unify(&init_ty, &acc_ty, args[0].1.span);
                    if self.world.has_ref(&acc_ty) {
                        return Err(Diagnostic::new(
                            "E0411",
                            args[0].1.span,
                            "parallel reduce result cannot contain a borrow",
                        ));
                    }
                    self.check_par_send(&acc_ty, args[0].1.span, "reduce result")?;
                    let op_cb = self.par_sync_callback(
                        &args[1].1,
                        vec![acc_ty.clone(), acc_ty.clone()],
                        acc_ty.clone(),
                        "reduce closure",
                    )?;
                    let op_ty = self.ty(op_cb);
                    let op_idx = push_ctx(op_cb, op_ty.clone());
                    reduce_fallback_init = Some((init_local, acc_ty.clone(), init_is_fn));
                    term_kind = PAR_TERM_COMBINE;
                    term_spec = Some(TermSpec::Reduce {
                        op_idx,
                        op_ty,
                        acc_ty,
                    });
                }
                _ => return Err(unknown(op, site)),
            }
        }

        let Some(term_spec) = term_spec else {
            return Err(Diagnostic::new(
                "E0501",
                span,
                "consume a parallel iterator with a terminal operation (sum, collect, for_each, reduce, fold, count, any, all, find_any, min, or max)",
            ));
        };

        // 3. Determine chunk accumulator type and chunk input slice type.
        let acc_ty = match &term_spec {
            TermSpec::ForEach { .. } => Ty::Unit,
            TermSpec::Sum { elem_ty, .. } => elem_ty.clone(),
            TermSpec::Count => Ty::USIZE,
            TermSpec::Any { .. } | TermSpec::All { .. } => Ty::Bool,
            TermSpec::Collect { item_ty } => Ty::vector(item_ty.clone()),
            TermSpec::FindAny {
                by_index, item_ty, ..
            }
            | TermSpec::MinMax {
                by_index, item_ty, ..
            } => {
                if *by_index {
                    Ty::option(Ty::USIZE)
                } else {
                    Ty::option(item_ty.clone())
                }
            }
            TermSpec::Reduce { acc_ty, .. } => Ty::option(acc_ty.clone()),
        };

        let ctx_types: Vec<Ty> = ctx_fields.iter().map(|f| f.ty.clone()).collect();
        let ctx_locals: Vec<Local> = ctx_fields.iter().map(|f| f.local).collect();
        let ctx_ty = Ty::Tuple(ctx_types);
        let ctx_val = self.value(ctx_ty.clone(), Rvalue::Aggregate(None, ctx_locals), span);

        let chunk_in_ty = match src_kind {
            PAR_SRC_ITER | PAR_SRC_INTO_VEC | PAR_SRC_INTO_ARR => {
                Ty::Slice(Box::new(elem_ty.clone())).reference(false)
            }
            PAR_SRC_ITER_MUT | PAR_SRC_CHUNKS_MUT => {
                Ty::Slice(Box::new(elem_ty.clone())).reference(true)
            }
            PAR_SRC_INTO_VEC_OWNED | PAR_SRC_INTO_ARR_OWNED => Ty::vector(elem_ty.clone()),
            _ => unreachable!(),
        };

        // 4. Lift synthetic chunk execution function.
        let chunk_sym = format!(
            "{}.__par_chunk_{}_{}_{}",
            self.body.name,
            span.file,
            span.start,
            self.body.locals.len()
        );
        let chunk_args = vec![
            chunk_in_ty.clone(),
            Ty::USIZE,
            ctx_ty.clone().reference(false),
        ];
        let chunk_sig = Signature {
            args: chunk_args.clone(),
            output: acc_ty.clone(),
            span,
            unsafe_: false,
            async_: false,
            export: None,
            import: None,
            inputs: (0..chunk_args.len())
                .map(|i| Regions::from([(vec![], format!("'par{i}"))]))
                .collect(),
            result_life: Regions::new(),
            params: self.sig.params.clone(),
        };
        let chunk_body = self.build_par_chunk_body(
            &chunk_sym,
            &chunk_sig,
            src_kind,
            &elem_ty,
            &ctx_fields,
            &pre_stages,
            &fold_spec,
            &post_stages,
            &term_spec,
            &acc_ty,
            span,
        )?;
        self.lifted.push((chunk_sig, chunk_body));

        let chunk_fn_ty = Ty::Fn(chunk_args, Box::new(acc_ty.clone()));
        let chunk_fn_local = self.value(chunk_fn_ty, Rvalue::Function(chunk_sym), span);

        // 5. Lift optional combine function for find_any / min / max / reduce.
        let combine_local = if matches!(term_kind, PAR_TERM_FIND_ANY | PAR_TERM_COMBINE) {
            let comb_sym = format!(
                "{}.__par_combine_{}_{}_{}",
                self.body.name,
                span.file,
                span.start,
                self.body.locals.len()
            );
            let comb_args = vec![
                Ty::Slice(Box::new(elem_ty.clone())).reference(false),
                ctx_ty.reference(false),
                acc_ty.clone(),
                acc_ty.clone(),
            ];
            let comb_sig = Signature {
                args: comb_args.clone(),
                output: acc_ty.clone(),
                span,
                unsafe_: false,
                async_: false,
                export: None,
                import: None,
                inputs: (0..comb_args.len())
                    .map(|i| Regions::from([(vec![], format!("'comb{i}"))]))
                    .collect(),
                result_life: Regions::new(),
                params: self.sig.params.clone(),
            };
            let comb_body = self.build_par_combine_body(
                &comb_sym,
                &comb_sig,
                &ctx_fields,
                &term_spec,
                &acc_ty,
                span,
            )?;
            self.lifted.push((comb_sig, comb_body));
            let comb_fn_ty = Ty::Fn(comb_args, Box::new(acc_ty.clone()));
            self.value(comb_fn_ty, Rvalue::Function(comb_sym), span)
        } else {
            self.constant(Ty::Unit, Constant::Unit, span)
        };

        let mode_val = src_kind | (term_kind << 3);
        let mode_local = self.constant(Ty::USIZE, Constant::Int(mode_val), span);

        let raw_result = self.value(
            acc_ty,
            Rvalue::Builtin(
                Builtin::Par(ParOp::ForRange),
                vec![
                    src_local,
                    chunk_size_local,
                    ctx_val,
                    chunk_fn_local,
                    combine_local,
                    mode_local,
                ],
            ),
            span,
        );

        // 6. Unwrap Option[usize] back to Option[&T] / Option[&mut T] if needed.
        if let Some((is_mut, elem)) = post_index_wrap {
            let (base_place, _) = reborrow_place.unwrap();
            let out_ty = Ty::option(elem.clone().reference(is_mut));
            let out = self.local(out_ty.clone(), span);
            let is_some = self.has_tag(&Place::new(raw_result), 1, span);
            let some_b = self.new_block();
            let none_b = self.new_block();
            let done_b = self.new_block();
            self.end(Term::If(is_some, some_b, none_b));
            self.current = some_b;
            let idx = self.take_payload(raw_result, 1, span);
            let r = self.value(
                elem.reference(is_mut),
                Rvalue::Borrow(is_mut, base_place.project(Projection::Index(idx))),
                span,
            );
            self.set(out, Rvalue::Aggregate(Some(1), vec![r]), span);
            self.jump(done_b);
            self.current = none_b;
            self.set(out, Rvalue::Aggregate(Some(0), vec![]), span);
            self.jump(done_b);
            self.current = done_b;
            return Ok(out);
        }

        // 7. Unwrap Option[Acc] with fallback `init` / `init_fn()` for reduce().
        if let Some((init_local, ret_ty, init_is_fn)) = reduce_fallback_init {
            let out = self.local(ret_ty.clone(), span);
            let is_some = self.has_tag(&Place::new(raw_result), 1, span);
            let some_b = self.new_block();
            let none_b = self.new_block();
            let done_b = self.new_block();
            self.end(Term::If(is_some, some_b, none_b));
            self.current = some_b;
            let val = self.take_payload(raw_result, 1, span);
            self.set(out, Rvalue::Read(Place::new(val)), span);
            self.jump(done_b);
            self.current = none_b;
            let fallback = if init_is_fn {
                self.invoke_local_callable(init_local, vec![], span)?
            } else {
                init_local
            };
            self.set(out, Rvalue::Read(Place::new(fallback)), span);
            self.jump(done_b);
            self.current = done_b;
            return Ok(out);
        }

        Ok(raw_result)
    }

    fn eval_par_init(&mut self, e: &Expr) -> DResult<(Local, Ty, bool)> {
        if let ExprKind::Closure(m, params, body) = &e.kind
            && params.is_empty()
        {
            let out = self.inf.fresh(Class::Any, e.span);
            let sig = Ty::Fn(vec![], Box::new(out.clone()));
            let id = self.closure(*m, params, body, Some(&sig), e.span)?;
            let raw_ty = self.ty(id);
            let (mode, _) = self.call_signature(&raw_ty, e.span)?;
            if mode != "Fn" {
                return Err(Diagnostic::new(
                    "E0501",
                    e.span,
                    format!("parallel identity closure must satisfy Fn, requires {mode}"),
                ));
            }
            self.check_par_sync(&raw_ty, e.span, "identity closure")?;
            return Ok((id, self.inf.defaulted(&out), true));
        }
        let id = self.expr(e, None)?;
        let ty = self.ty(id);
        if let Ok((mode, Ty::Fn(inputs, out))) = self.call_signature(&ty, e.span)
            && inputs.is_empty()
        {
            if mode != "Fn" {
                return Err(Diagnostic::new(
                    "E0501",
                    e.span,
                    format!("parallel identity callable must satisfy Fn, requires {mode}"),
                ));
            }
            self.check_par_sync(&ty, e.span, "identity callable")?;
            return Ok((id, (*out).clone(), true));
        }
        Ok((id, ty, false))
    }

    fn invoke_local_callable(&mut self, id: Local, args: Vec<Local>, span: Span) -> DResult<Local> {
        let t = self.ty(id);
        let (_, Ty::Fn(inputs, result)) = self.call_signature(&t, span)? else {
            unreachable!()
        };
        for (&a, want) in args.iter().zip(&inputs) {
            self.expect(a, want, span)?;
        }
        let rhs = if let Ty::Closure(env) = &t {
            let mut fields = self.environment_args(Storage::temp(id, t.clone()), env, span)?;
            fields.extend(args);
            Rvalue::InvokeEnv(env.symbol.clone(), fields)
        } else {
            Rvalue::Indirect(id, args)
        };
        Ok(self.value(*result, rhs, span))
    }

    fn apply_ctx_cb(
        &mut self,
        ctx_local: Local,
        field_idx: usize,
        cb_ty: &Ty,
        args: Vec<Local>,
        span: Span,
    ) -> DResult<Local> {
        let (_, Ty::Fn(_, result)) = self.call_signature(cb_ty, span)? else {
            unreachable!()
        };
        let cb_place = Place::new(ctx_local)
            .project(Projection::Deref)
            .project(Projection::Field(field_idx));
        let rhs = if let Ty::Closure(env) = cb_ty {
            let mut fields = self.environment_args(
                Storage {
                    place: cb_place,
                    ty: cb_ty.clone(),
                    writable: false,
                },
                env,
                span,
            )?;
            fields.extend(args);
            Rvalue::InvokeEnv(env.symbol.clone(), fields)
        } else {
            let fn_slot = self.value(cb_ty.clone(), Rvalue::Read(cb_place), span);
            Rvalue::Indirect(fn_slot, args)
        };
        Ok(self.value(*result, rhs, span))
    }

    #[allow(clippy::too_many_arguments)]
    fn build_par_chunk_body(
        &mut self,
        sym: &str,
        sig: &Signature,
        src_kind: u128,
        elem_ty: &Ty,
        ctx_fields: &[CtxField],
        pre_stages: &[PipeStage],
        fold_spec: &Option<FoldSpec>,
        post_stages: &[PipeStage],
        term_spec: &TermSpec,
        acc_ty: &Ty,
        span: Span,
    ) -> DResult<Body> {
        let mut child = Checker::new(self.world, sym, sig);
        child.inf = std::mem::take(&mut self.inf);

        let chunk_param = child.local(sig.args[0].clone(), span);
        let start_param = child.local(sig.args[1].clone(), span);
        let ctx_param = child.local(sig.args[2].clone(), span);

        let zero = child.constant(Ty::USIZE, Constant::Int(0), span);
        let one = child.constant(Ty::USIZE, Constant::Int(1), span);

        let is_owned_vec = matches!(src_kind, PAR_SRC_INTO_VEC_OWNED | PAR_SRC_INTO_ARR_OWNED);
        let cursor = if is_owned_vec {
            Some(child.sequence_owner(chunk_param, span))
        } else {
            None
        };

        // Initialize chunk accumulator in scope 0.
        let acc = match term_spec {
            TermSpec::ForEach { .. } => child.constant(Ty::Unit, Constant::Unit, span),
            TermSpec::Sum { elem_ty, .. } => {
                child.value(elem_ty.clone(), Rvalue::Number("0".into()), span)
            }
            TermSpec::Count => child.constant(Ty::USIZE, Constant::Int(0), span),
            TermSpec::Any { .. } => child.constant(Ty::Bool, Constant::Bool(false), span),
            TermSpec::All { .. } => child.constant(Ty::Bool, Constant::Bool(true), span),
            TermSpec::Collect { .. } => child.alloc_fn("Vec.new", &[], Some(acc_ty), span)?,
            TermSpec::FindAny { .. } | TermSpec::MinMax { .. } | TermSpec::Reduce { .. } => {
                child.value(acc_ty.clone(), Rvalue::Aggregate(Some(0), vec![]), span)
            }
        };

        let fold_acc = if let Some(fs) = fold_spec {
            let init_val = if fs.init_is_fn {
                let init_ty = ctx_fields[fs.init_idx].ty.clone();
                child.apply_ctx_cb(ctx_param, fs.init_idx, &init_ty, vec![], fs.site)?
            } else if fs.init_is_copy {
                let init_place = Place::new(ctx_param)
                    .project(Projection::Deref)
                    .project(Projection::Field(fs.init_idx));
                child.value(fs.init_ty.clone(), Rvalue::Read(init_place), fs.site)
            } else {
                let key = fs.init_clone_key.clone().unwrap();
                let init_place = Place::new(ctx_param)
                    .project(Projection::Deref)
                    .project(Projection::Field(fs.init_idx));
                let init_ref = Storage {
                    place: init_place,
                    ty: fs.init_ty.clone(),
                    writable: false,
                };
                child.invoke(&key, Some(init_ref), &[], fs.site)?
            };
            let slot = child.local(fs.acc_ty.clone(), fs.site);
            child.set(slot, Rvalue::Read(Place::new(init_val)), fs.site);
            Some(slot)
        } else {
            None
        };

        let exit = child.new_block();

        if src_kind == PAR_SRC_CHUNKS_MUT {
            // Single chunk item: `chunk_param` is `&mut [T]`.
            child.scopes.push(Scope::default());
            let mut value = Some(chunk_param);
            for stage in pre_stages {
                value = Some(child.emit_par_stage(ctx_param, stage, value.unwrap(), exit)?);
                if !child.open() {
                    break;
                }
            }
            if child.open()
                && let Some(val) = value
            {
                if let (Some(fs), Some(f_acc)) = (fold_spec, fold_acc) {
                    let next = child.apply_ctx_cb(
                        ctx_param,
                        fs.op_idx,
                        &fs.op_ty,
                        vec![f_acc, val],
                        fs.site,
                    )?;
                    child.set(f_acc, Rvalue::Read(Place::new(next)), fs.site);
                } else {
                    child.emit_par_term(
                        ctx_param,
                        chunk_param,
                        zero,
                        start_param,
                        term_spec,
                        acc,
                        val,
                        exit,
                        span,
                    )?;
                }
            }
            if child.open() {
                child.cleanup(child.scopes.len() - 1, None, span);
                child.jump(exit);
            }
            child.scopes.pop();
            child.current = exit;
        } else {
            // Element loop over `[0..len)`.
            let len = if let Some(cur) = cursor {
                child.value(Ty::USIZE, Rvalue::Len(Place::new(cur)), span)
            } else {
                child.value(
                    Ty::USIZE,
                    Rvalue::Len(Place::new(chunk_param).project(Projection::Deref)),
                    span,
                )
            };
            let idx = child.local(Ty::USIZE, span);
            child.set(idx, Rvalue::Read(Place::new(zero)), span);
            let test = child.new_block();
            let run = child.new_block();
            let advance = child.new_block();
            child.jump(test);
            child.current = test;
            let more = child.value(Ty::Bool, Rvalue::Binary("<".into(), idx, len), span);
            child.end(Term::If(more, run, exit));

            child.current = run;
            child.scopes.push(Scope::default());
            let mut value = match src_kind {
                PAR_SRC_ITER => {
                    let p = Place::new(chunk_param)
                        .project(Projection::Deref)
                        .project(Projection::Index(idx));
                    child.value(
                        elem_ty.clone().reference(false),
                        Rvalue::Borrow(false, p),
                        span,
                    )
                }
                PAR_SRC_ITER_MUT => {
                    let p = Place::new(chunk_param)
                        .project(Projection::Deref)
                        .project(Projection::Index(idx));
                    child.value(
                        elem_ty.clone().reference(true),
                        Rvalue::Borrow(true, p),
                        span,
                    )
                }
                PAR_SRC_INTO_VEC | PAR_SRC_INTO_ARR => {
                    let p = Place::new(chunk_param)
                        .project(Projection::Deref)
                        .project(Projection::Index(idx));
                    child.value(elem_ty.clone(), Rvalue::Read(p), span)
                }
                PAR_SRC_INTO_VEC_OWNED | PAR_SRC_INTO_ARR_OWNED => {
                    child.cursor_next(cursor.unwrap(), elem_ty.clone(), span)?
                }
                _ => unreachable!(),
            };

            let mut survived = true;
            for stage in pre_stages {
                value = child.emit_par_stage(ctx_param, stage, value, advance)?;
                if !child.open() {
                    survived = false;
                    break;
                }
            }
            if survived && child.open() {
                if let (Some(fs), Some(f_acc)) = (fold_spec, fold_acc) {
                    let next = child.apply_ctx_cb(
                        ctx_param,
                        fs.op_idx,
                        &fs.op_ty,
                        vec![f_acc, value],
                        fs.site,
                    )?;
                    child.set(f_acc, Rvalue::Read(Place::new(next)), fs.site);
                } else {
                    child.emit_par_term(
                        ctx_param,
                        chunk_param,
                        idx,
                        start_param,
                        term_spec,
                        acc,
                        value,
                        exit,
                        span,
                    )?;
                }
            }
            if child.open() {
                child.cleanup(child.scopes.len() - 1, None, span);
                child.jump(advance);
            }
            child.scopes.pop();

            child.current = advance;
            child.set(idx, Rvalue::Binary("+".into(), idx, one), span);
            child.jump(test);
            child.current = exit;
        }

        // Post-fold stages + terminal run once per chunk after the element loop finishes.
        if let Some(f_acc) = fold_acc {
            let post_exit = child.new_block();
            child.scopes.push(Scope::default());
            let mut value = f_acc;
            let mut ok = true;
            for stage in post_stages {
                value = child.emit_par_stage(ctx_param, stage, value, post_exit)?;
                if !child.open() {
                    ok = false;
                    break;
                }
            }
            if ok && child.open() {
                child.emit_par_term(
                    ctx_param,
                    chunk_param,
                    zero,
                    start_param,
                    term_spec,
                    acc,
                    value,
                    post_exit,
                    span,
                )?;
            }
            if child.open() {
                child.cleanup(child.scopes.len() - 1, None, span);
                child.jump(post_exit);
            }
            child.scopes.pop();
            child.current = post_exit;
        }

        child.return_value(acc, span);
        self.inf = child.inf;
        self.warnings.extend(child.warnings);
        self.lifted.extend(child.lifted);
        Ok(child.body)
    }

    fn emit_par_stage(
        &mut self,
        ctx_param: Local,
        stage: &PipeStage,
        value: Local,
        skip_target: BlockId,
    ) -> DResult<Local> {
        match stage {
            PipeStage::Map {
                cb_idx,
                cb_ty,
                site,
                ..
            } => self.apply_ctx_cb(ctx_param, *cb_idx, cb_ty, vec![value], *site),
            PipeStage::Filter {
                cb_idx,
                cb_ty,
                site,
            } => {
                let view = self.value(
                    self.ty(value).reference(false),
                    Rvalue::Borrow(false, Place::new(value)),
                    *site,
                );
                let ok = self.apply_ctx_cb(ctx_param, *cb_idx, cb_ty, vec![view], *site)?;
                self.emit(Op::End(view), *site);
                let keep = self.new_block();
                let drop_b = self.new_block();
                self.end(Term::If(ok, keep, drop_b));
                self.current = drop_b;
                self.cleanup(self.scopes.len() - 1, None, *site);
                self.jump(skip_target);
                self.current = keep;
                Ok(value)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_par_term(
        &mut self,
        ctx_param: Local,
        chunk_param: Local,
        idx: Local,
        start_param: Local,
        term: &TermSpec,
        acc: Local,
        value: Local,
        exit: BlockId,
        span: Span,
    ) -> DResult<()> {
        match term {
            TermSpec::ForEach { cb_idx, cb_ty } => {
                self.apply_ctx_cb(ctx_param, *cb_idx, cb_ty, vec![value], span)?;
            }
            TermSpec::Count => {
                let one = self.constant(Ty::USIZE, Constant::Int(1), span);
                self.set(acc, Rvalue::Binary("+".into(), acc, one), span);
            }
            TermSpec::Sum {
                elem_ty,
                deref_item,
            } => {
                let addend = if *deref_item {
                    self.value(
                        elem_ty.clone(),
                        Rvalue::Read(Place::new(value).project(Projection::Deref)),
                        span,
                    )
                } else {
                    value
                };
                self.set(acc, Rvalue::Binary("+".into(), acc, addend), span);
            }
            TermSpec::Any { cb_idx, cb_ty } => {
                let hit = self.apply_ctx_cb(ctx_param, *cb_idx, cb_ty, vec![value], span)?;
                let yes = self.new_block();
                let no = self.new_block();
                self.end(Term::If(hit, yes, no));
                self.current = yes;
                let t = self.constant(Ty::Bool, Constant::Bool(true), span);
                self.set(acc, Rvalue::Read(Place::new(t)), span);
                self.cleanup(self.scopes.len() - 1, None, span);
                self.jump(exit);
                self.current = no;
            }
            TermSpec::All { cb_idx, cb_ty } => {
                let ok = self.apply_ctx_cb(ctx_param, *cb_idx, cb_ty, vec![value], span)?;
                let yes = self.new_block();
                let no = self.new_block();
                self.end(Term::If(ok, yes, no));
                self.current = no;
                let f = self.constant(Ty::Bool, Constant::Bool(false), span);
                self.set(acc, Rvalue::Read(Place::new(f)), span);
                self.cleanup(self.scopes.len() - 1, None, span);
                self.jump(exit);
                self.current = yes;
            }
            TermSpec::Collect { .. } => {
                let recv =
                    self.borrow_storage(Storage::temp(acc, self.ty(acc)), true, None, span)?;
                self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Push, vec![recv, value]),
                    span,
                );
            }
            TermSpec::FindAny {
                cb_idx,
                cb_ty,
                by_index,
                ..
            } => {
                let view = self.value(
                    self.ty(value).reference(false),
                    Rvalue::Borrow(false, Place::new(value)),
                    span,
                );
                let hit = self.apply_ctx_cb(ctx_param, *cb_idx, cb_ty, vec![view], span)?;
                self.emit(Op::End(view), span);
                let found = self.new_block();
                let miss = self.new_block();
                self.end(Term::If(hit, found, miss));
                self.current = found;
                let payload = if *by_index {
                    self.value(
                        Ty::USIZE,
                        Rvalue::Binary("+".into(), start_param, idx),
                        span,
                    )
                } else {
                    value
                };
                self.set(acc, Rvalue::Aggregate(Some(1), vec![payload]), span);
                self.cleanup(self.scopes.len() - 1, None, span);
                self.jump(exit);
                self.current = miss;
            }
            TermSpec::MinMax {
                cmp,
                by_index,
                item_ty,
                ..
            } => {
                let has = self.has_tag(&Place::new(acc), 1, span);
                let combine = self.new_block();
                let take_new = self.new_block();
                let done = self.new_block();
                self.end(Term::If(has, combine, take_new));

                self.current = take_new;
                let new_payload = if *by_index {
                    self.value(
                        Ty::USIZE,
                        Rvalue::Binary("+".into(), start_param, idx),
                        span,
                    )
                } else {
                    value
                };
                self.set(acc, Rvalue::Aggregate(Some(1), vec![new_payload]), span);
                self.jump(done);

                self.current = combine;
                let prev = self.take_payload(acc, 1, span);
                let better = if *by_index {
                    let prev_local = self.value(
                        Ty::USIZE,
                        Rvalue::Binary("-".into(), prev, start_param),
                        span,
                    );
                    let cur_p = Place::new(chunk_param)
                        .project(Projection::Deref)
                        .project(Projection::Index(idx));
                    let prev_p = Place::new(chunk_param)
                        .project(Projection::Deref)
                        .project(Projection::Index(prev_local));
                    self.emit_par_cmp_places(cmp, item_ty, cur_p, prev_p, span)?
                } else {
                    self.emit_par_cmp_locals(cmp, value, prev, span)?
                };
                let keep_prev = self.new_block();
                self.end(Term::If(better, take_new, keep_prev));
                self.current = keep_prev;
                self.set(acc, Rvalue::Aggregate(Some(1), vec![prev]), span);
                self.jump(done);
                self.current = done;
            }
            TermSpec::Reduce { op_idx, op_ty, .. } => {
                let has = self.has_tag(&Place::new(acc), 1, span);
                let combine = self.new_block();
                let first = self.new_block();
                let done = self.new_block();
                self.end(Term::If(has, combine, first));
                self.current = first;
                self.set(acc, Rvalue::Aggregate(Some(1), vec![value]), span);
                self.jump(done);
                self.current = combine;
                let prev = self.take_payload(acc, 1, span);
                let next = self.apply_ctx_cb(ctx_param, *op_idx, op_ty, vec![prev, value], span)?;
                self.set(acc, Rvalue::Aggregate(Some(1), vec![next]), span);
                self.jump(done);
                self.current = done;
            }
        }
        Ok(())
    }

    fn emit_par_cmp_locals(
        &mut self,
        cmp: &CmpKind,
        a: Local,
        b: Local,
        span: Span,
    ) -> DResult<Local> {
        match cmp {
            CmpKind::Primitive(is_min) => {
                let op = if *is_min { "<" } else { ">" };
                Ok(self.value(Ty::Bool, Rvalue::Binary(op.into(), a, b), span))
            }
            CmpKind::Ord(key, is_min) => {
                let (lhs, rhs) = if *is_min { (a, b) } else { (b, a) };
                let lhs_r = self.value(
                    self.ty(lhs).reference(false),
                    Rvalue::Borrow(false, Place::new(lhs)),
                    span,
                );
                let rhs_r = self.value(
                    self.ty(rhs).reference(false),
                    Rvalue::Borrow(false, Place::new(rhs)),
                    span,
                );
                let res = self.value(
                    Ty::Bool,
                    Rvalue::Call(key.clone(), vec![lhs_r, rhs_r]),
                    span,
                );
                self.emit(Op::End(rhs_r), span);
                self.emit(Op::End(lhs_r), span);
                Ok(res)
            }
        }
    }

    fn emit_par_cmp_places(
        &mut self,
        cmp: &CmpKind,
        elem_ty: &Ty,
        a: Place,
        b: Place,
        span: Span,
    ) -> DResult<Local> {
        match cmp {
            CmpKind::Primitive(is_min) => {
                let av = self.value(elem_ty.clone(), Rvalue::Read(a), span);
                let bv = self.value(elem_ty.clone(), Rvalue::Read(b), span);
                let op = if *is_min { "<" } else { ">" };
                Ok(self.value(Ty::Bool, Rvalue::Binary(op.into(), av, bv), span))
            }
            CmpKind::Ord(key, is_min) => {
                let (lhs_p, rhs_p) = if *is_min { (a, b) } else { (b, a) };
                let lhs_r = self.value(
                    elem_ty.clone().reference(false),
                    Rvalue::Borrow(false, lhs_p),
                    span,
                );
                let rhs_r = self.value(
                    elem_ty.clone().reference(false),
                    Rvalue::Borrow(false, rhs_p),
                    span,
                );
                let res = self.value(
                    Ty::Bool,
                    Rvalue::Call(key.clone(), vec![lhs_r, rhs_r]),
                    span,
                );
                self.emit(Op::End(rhs_r), span);
                self.emit(Op::End(lhs_r), span);
                Ok(res)
            }
        }
    }

    fn build_par_combine_body(
        &mut self,
        sym: &str,
        sig: &Signature,
        _ctx_fields: &[CtxField],
        term_spec: &TermSpec,
        acc_ty: &Ty,
        span: Span,
    ) -> DResult<Body> {
        let mut child = Checker::new(self.world, sym, sig);
        child.inf = std::mem::take(&mut self.inf);

        let slice_param = child.local(sig.args[0].clone(), span);
        let ctx_param = child.local(sig.args[1].clone(), span);
        let acc_a = child.local(sig.args[2].clone(), span);
        let acc_b = child.local(sig.args[3].clone(), span);

        let out = child.local(acc_ty.clone(), span);
        let has_a = child.has_tag(&Place::new(acc_a), 1, span);
        let a_some = child.new_block();
        let a_none = child.new_block();
        let done = child.new_block();
        child.end(Term::If(has_a, a_some, a_none));

        child.current = a_none;
        child.set(out, Rvalue::Read(Place::new(acc_b)), span);
        child.jump(done);

        child.current = a_some;
        match term_spec {
            TermSpec::FindAny { .. } => {
                child.set(out, Rvalue::Read(Place::new(acc_a)), span);
                child.jump(done);
            }
            TermSpec::MinMax {
                cmp,
                by_index,
                item_ty,
                ..
            } => {
                let has_b = child.has_tag(&Place::new(acc_b), 1, span);
                let both = child.new_block();
                let only_a = child.new_block();
                child.end(Term::If(has_b, both, only_a));

                child.current = only_a;
                child.set(out, Rvalue::Read(Place::new(acc_a)), span);
                child.jump(done);

                child.current = both;
                let va = child.take_payload(acc_a, 1, span);
                let vb = child.take_payload(acc_b, 1, span);
                let b_better = if *by_index {
                    let pa = Place::new(slice_param)
                        .project(Projection::Deref)
                        .project(Projection::Index(va));
                    let pb = Place::new(slice_param)
                        .project(Projection::Deref)
                        .project(Projection::Index(vb));
                    child.emit_par_cmp_places(cmp, item_ty, pb, pa, span)?
                } else {
                    child.emit_par_cmp_locals(cmp, vb, va, span)?
                };
                let pick_b = child.new_block();
                let pick_a = child.new_block();
                child.end(Term::If(b_better, pick_b, pick_a));
                child.current = pick_b;
                child.set(out, Rvalue::Aggregate(Some(1), vec![vb]), span);
                child.jump(done);
                child.current = pick_a;
                child.set(out, Rvalue::Aggregate(Some(1), vec![va]), span);
                child.jump(done);
            }
            TermSpec::Reduce { op_idx, op_ty, .. } => {
                let has_b = child.has_tag(&Place::new(acc_b), 1, span);
                let both = child.new_block();
                let only_a = child.new_block();
                child.end(Term::If(has_b, both, only_a));

                child.current = only_a;
                child.set(out, Rvalue::Read(Place::new(acc_a)), span);
                child.jump(done);

                child.current = both;
                let va = child.take_payload(acc_a, 1, span);
                let vb = child.take_payload(acc_b, 1, span);
                let merged = child.apply_ctx_cb(ctx_param, *op_idx, op_ty, vec![va, vb], span)?;
                child.set(out, Rvalue::Aggregate(Some(1), vec![merged]), span);
                child.jump(done);
            }
            _ => unreachable!(),
        }

        child.current = done;
        child.return_value(out, span);
        self.inf = child.inf;
        self.warnings.extend(child.warnings);
        self.lifted.extend(child.lifted);
        Ok(child.body)
    }
}
