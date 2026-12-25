//! Checked lowering for `std.sync` host intrinsics (`__sync.*`).
use super::expr::arity;
use super::*;
use crate::concurrency::builtin_concurrency_adt;

fn sibling_adt(current: &str, target: &str) -> String {
    if let Some(rest) = current.strip_prefix("__lib")
        && let Some((id, _)) = rest.split_once('_')
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
    {
        format!("__lib{id}_{target}")
    } else {
        target.to_owned()
    }
}

fn atomic_elem_ty(kind: &str, args: &[Ty], span: Span) -> DResult<Ty> {
    match kind {
        "AtomicBool" => Ok(Ty::Bool),
        "AtomicI32" => Ok(Ty::I32),
        "AtomicI64" => Ok(Ty::Int(Int {
            signed: true,
            bits: 64,
        })),
        "AtomicU32" => Ok(Ty::U32),
        "AtomicU64" => Ok(Ty::Int(Int {
            signed: false,
            bits: 64,
        })),
        "AtomicIsize" => Ok(Ty::Int(Int {
            signed: true,
            bits: 0,
        })),
        "AtomicUsize" => Ok(Ty::USIZE),
        "AtomicPtr" if args.len() == 1 => Ok(Ty::Raw(true, Box::new(args[0].clone()))),
        _ => Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected an atomic type, found '{kind}'"),
        )),
    }
}

fn atomic_is_int(kind: &str) -> bool {
    matches!(
        kind,
        "AtomicI32" | "AtomicI64" | "AtomicU32" | "AtomicU64" | "AtomicIsize" | "AtomicUsize"
    )
}

fn atomic_lock_free_tag(method: &str) -> Option<u128> {
    match method {
        "atomic_bool_is_lock_free" => Some(0),
        "atomic_i32_is_lock_free" => Some(1),
        "atomic_i64_is_lock_free" => Some(2),
        "atomic_u32_is_lock_free" => Some(3),
        "atomic_u64_is_lock_free" => Some(4),
        "atomic_isize_is_lock_free" => Some(5),
        "atomic_usize_is_lock_free" => Some(6),
        "atomic_ptr_is_lock_free" => Some(7),
        _ => None,
    }
}

impl Checker<'_> {
    fn sync_expect_adt<'b>(
        &self,
        ty: &'b Ty,
        want: &str,
        span: Span,
    ) -> DResult<(&'b str, &'b [Ty])> {
        if let Ty::Adt(name, args) = ty
            && builtin_concurrency_adt(self.world, name) == Some(want)
        {
            return Ok((name.as_str(), args.as_slice()));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected '{want}', found '{ty}'"),
        ))
    }

    fn sync_expect_ref_adt(
        &self,
        ty: &Ty,
        want: &str,
        need_mut: bool,
        span: Span,
    ) -> DResult<(String, Vec<Ty>)> {
        if let Ty::Ref(mutable, inner) = ty
            && (!need_mut || *mutable)
        {
            let (name, args) = self.sync_expect_adt(inner, want, span)?;
            return Ok((name.to_owned(), args.to_vec()));
        }
        let prefix = if need_mut { "&mut " } else { "&" };
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected '{prefix}{want}', found '{ty}'"),
        ))
    }

    fn sync_expect_ordering(&mut self, expr: &Expr) -> DResult<Local> {
        let local = self.expr(expr, None)?;
        let ty = self.ty(local);
        if let Ty::Adt(name, args) = &ty
            && args.is_empty()
            && crate::concurrency::canonical_adt_name(name) == "Ordering"
            && let Some(def) = self.world.defs.get(name)
            && def.is_enum()
            && def.variants.len() == 5
        {
            return Ok(local);
        }
        Err(Diagnostic::new(
            "E0301",
            expr.span,
            format!("expected 'std.sync.Ordering', found '{ty}'"),
        ))
    }

    fn sync_expect_atomic_ref(&self, ty: &Ty, span: Span) -> DResult<(&'static str, Ty)> {
        let Ty::Ref(_, inner) = ty else {
            return Err(Diagnostic::new("E0301", span, "expected atomic reference"));
        };
        let Ty::Adt(name, targs) = inner.as_ref() else {
            return Err(Diagnostic::new("E0301", span, "expected atomic reference"));
        };
        let kind = builtin_concurrency_adt(self.world, name)
            .ok_or_else(|| Diagnostic::new("E0301", span, "expected atomic reference"))?;
        let elem = atomic_elem_ty(kind, targs, span)?;
        Ok((kind, elem))
    }

    fn sync_expected_adt(
        &self,
        expected: Option<&Ty>,
        want: &str,
        span: Span,
    ) -> DResult<(String, Vec<Ty>)> {
        if let Some(t) = expected.map(|t| self.inf.resolve(t)) {
            let (name, args) = self.sync_expect_adt(&t, want, span)?;
            return Ok((name.to_owned(), args.to_vec()));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("cannot infer target type '{want}'"),
        ))
    }

    pub(super) fn sync_host_call(
        &mut self,
        method: &str,
        args: &[(Option<Name>, Expr)],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        self.world.require(Layer::Std, span, "std.sync")?;
        if args.iter().any(|a| a.0.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "expected positional arguments",
            ));
        }

        if let Some(tag) = atomic_lock_free_tag(method) {
            arity(args.len(), 0, span)?;
            let code = self.constant(Ty::U8, Constant::Int(tag), span);
            return Ok(self.value(
                Ty::Bool,
                Rvalue::Builtin(Builtin::Sync(SyncOp::AtomicIsLockFree), vec![code]),
                span,
            ));
        }

        match method {
            // ---------------------------------------------------------------
            // Arc / Weak
            // ---------------------------------------------------------------
            "arc_new" => {
                arity(args.len(), 1, span)?;
                let (adt, targs) = self.sync_expected_adt(expected, "Arc", span)?;
                let elem = targs.first().ok_or_else(|| {
                    Diagnostic::new("E0301", span, "Arc requires 1 type argument")
                })?;
                let val = self.expr(&args[0].1, Some(elem))?;
                let out = Ty::adt(&adt, vec![elem.clone()]);
                Ok(self.value(
                    out,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::ArcNew), vec![val]),
                    span,
                ))
            }
            "arc_clone" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.sync_expect_ref_adt(&recv_ty, "Arc", false, span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::ArcClone), vec![recv]),
                    span,
                ))
            }
            "arc_downgrade" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.sync_expect_ref_adt(&recv_ty, "Arc", false, span)?;
                let weak_name = sibling_adt(&adt, "Weak");
                Ok(self.value(
                    Ty::adt(&weak_name, targs),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::ArcDowngrade), vec![recv]),
                    span,
                ))
            }
            "arc_strong_count" | "arc_weak_count" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Arc", false, span)?;
                let op = if method == "arc_strong_count" {
                    SyncOp::ArcStrongCount
                } else {
                    SyncOp::ArcWeakCount
                };
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Sync(op), vec![recv]),
                    span,
                ))
            }
            "arc_ptr_eq" => {
                arity(args.len(), 2, span)?;
                let lhs = self.expr(&args[0].1, None)?;
                let lhs_ty = self.ty(lhs);
                self.sync_expect_ref_adt(&lhs_ty, "Arc", false, span)?;
                let rhs = self.expr(&args[1].1, Some(&lhs_ty))?;
                Ok(self.value(
                    Ty::Bool,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::ArcPtrEq), vec![lhs, rhs]),
                    span,
                ))
            }
            "arc_get_mut" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "Arc", true, span)?;
                let out = Ty::option(targs[0].clone().reference(true));
                Ok(self.value(
                    out,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::ArcGetMut), vec![recv]),
                    span,
                ))
            }
            "arc_try_unwrap" => {
                arity(args.len(), 1, span)?;
                let arc = self.expr(&args[0].1, None)?;
                let arc_ty = self.ty(arc);
                let (_, targs) = self.sync_expect_adt(&arc_ty, "Arc", span)?;
                let out = Ty::result(targs[0].clone(), arc_ty.clone());
                Ok(self.value(
                    out,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::ArcTryUnwrap), vec![arc]),
                    span,
                ))
            }
            "arc_deref" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "Arc", false, span)?;
                Ok(self.value(
                    targs[0].clone().reference(false),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::ArcDeref), vec![recv]),
                    span,
                ))
            }
            "weak_new" => {
                arity(args.len(), 0, span)?;
                let (adt, targs) = self.sync_expected_adt(expected, "Weak", span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::WeakNew), vec![]),
                    span,
                ))
            }
            "weak_clone" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.sync_expect_ref_adt(&recv_ty, "Weak", false, span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::WeakClone), vec![recv]),
                    span,
                ))
            }
            "weak_upgrade" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.sync_expect_ref_adt(&recv_ty, "Weak", false, span)?;
                let arc_name = sibling_adt(&adt, "Arc");
                Ok(self.value(
                    Ty::option(Ty::adt(&arc_name, targs)),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::WeakUpgrade), vec![recv]),
                    span,
                ))
            }
            "weak_strong_count" | "weak_weak_count" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Weak", false, span)?;
                let op = if method == "weak_strong_count" {
                    SyncOp::WeakStrongCount
                } else {
                    SyncOp::WeakWeakCount
                };
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Sync(op), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Rc
            // ---------------------------------------------------------------
            "rc_new" => {
                arity(args.len(), 1, span)?;
                let (adt, targs) = self.sync_expected_adt(expected, "Rc", span)?;
                let elem = targs
                    .first()
                    .ok_or_else(|| Diagnostic::new("E0301", span, "Rc requires 1 type argument"))?;
                let val = self.expr(&args[0].1, Some(elem))?;
                Ok(self.value(
                    Ty::adt(&adt, vec![elem.clone()]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RcNew), vec![val]),
                    span,
                ))
            }
            "rc_clone" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.sync_expect_ref_adt(&recv_ty, "Rc", false, span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RcClone), vec![recv]),
                    span,
                ))
            }
            "rc_strong_count" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Rc", false, span)?;
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RcStrongCount), vec![recv]),
                    span,
                ))
            }
            "rc_deref" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "Rc", false, span)?;
                Ok(self.value(
                    targs[0].clone().reference(false),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RcDeref), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Mutex / MutexGuard
            // ---------------------------------------------------------------
            "mutex_new" => {
                arity(args.len(), 1, span)?;
                let (adt, targs) = self.sync_expected_adt(expected, "Mutex", span)?;
                let elem = targs.first().ok_or_else(|| {
                    Diagnostic::new("E0301", span, "Mutex requires 1 type argument")
                })?;
                let val = self.expr(&args[0].1, Some(elem))?;
                Ok(self.value(
                    Ty::adt(&adt, vec![elem.clone()]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::MutexNew), vec![val]),
                    span,
                ))
            }
            "mutex_lock" | "mutex_try_lock" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.sync_expect_ref_adt(&recv_ty, "Mutex", false, span)?;
                let guard_ty = Ty::adt(&sibling_adt(&adt, "MutexGuard"), targs);
                if method == "mutex_lock" {
                    Ok(self.value(
                        guard_ty,
                        Rvalue::Builtin(Builtin::Sync(SyncOp::MutexLock), vec![recv]),
                        span,
                    ))
                } else {
                    Ok(self.value(
                        Ty::option(guard_ty),
                        Rvalue::Builtin(Builtin::Sync(SyncOp::MutexTryLock), vec![recv]),
                        span,
                    ))
                }
            }
            "mutex_unlock" => {
                arity(args.len(), 1, span)?;
                let guard = self.expr(&args[0].1, None)?;
                let guard_ty = self.ty(guard);
                self.sync_expect_adt(&guard_ty, "MutexGuard", span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::MutexUnlock), vec![guard]),
                    span,
                ))
            }
            "mutex_into_inner" => {
                arity(args.len(), 1, span)?;
                let mu = self.expr(&args[0].1, None)?;
                let mu_ty = self.ty(mu);
                let (_, targs) = self.sync_expect_adt(&mu_ty, "Mutex", span)?;
                Ok(self.value(
                    targs[0].clone(),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::MutexIntoInner), vec![mu]),
                    span,
                ))
            }
            "mutex_guard_deref" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "MutexGuard", false, span)?;
                Ok(self.value(
                    targs[0].clone().reference(false),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::MutexGuardDeref), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // RwLock / Guards
            // ---------------------------------------------------------------
            "rwlock_new" => {
                arity(args.len(), 1, span)?;
                let (adt, targs) = self.sync_expected_adt(expected, "RwLock", span)?;
                let elem = targs.first().ok_or_else(|| {
                    Diagnostic::new("E0301", span, "RwLock requires 1 type argument")
                })?;
                let val = self.expr(&args[0].1, Some(elem))?;
                Ok(self.value(
                    Ty::adt(&adt, vec![elem.clone()]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RwLockNew), vec![val]),
                    span,
                ))
            }
            "rwlock_read" | "rwlock_try_read" | "rwlock_write" | "rwlock_try_write" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.sync_expect_ref_adt(&recv_ty, "RwLock", false, span)?;
                let (op, guard_kind, optional) = match method {
                    "rwlock_read" => (SyncOp::RwLockRead, "RwLockReadGuard", false),
                    "rwlock_try_read" => (SyncOp::RwLockTryRead, "RwLockReadGuard", true),
                    "rwlock_write" => (SyncOp::RwLockWrite, "RwLockWriteGuard", false),
                    _ => (SyncOp::RwLockTryWrite, "RwLockWriteGuard", true),
                };
                let guard_ty = Ty::adt(&sibling_adt(&adt, guard_kind), targs);
                let out = if optional {
                    Ty::option(guard_ty)
                } else {
                    guard_ty
                };
                Ok(self.value(out, Rvalue::Builtin(Builtin::Sync(op), vec![recv]), span))
            }
            "rwlock_unlock_read" | "rwlock_unlock_write" => {
                arity(args.len(), 1, span)?;
                let guard = self.expr(&args[0].1, None)?;
                let guard_ty = self.ty(guard);
                let kind = if method == "rwlock_unlock_read" {
                    "RwLockReadGuard"
                } else {
                    "RwLockWriteGuard"
                };
                self.sync_expect_adt(&guard_ty, kind, span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RwLockUnlock), vec![guard]),
                    span,
                ))
            }
            "rwlock_into_inner" => {
                arity(args.len(), 1, span)?;
                let rw = self.expr(&args[0].1, None)?;
                let rw_ty = self.ty(rw);
                let (_, targs) = self.sync_expect_adt(&rw_ty, "RwLock", span)?;
                Ok(self.value(
                    targs[0].clone(),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RwLockIntoInner), vec![rw]),
                    span,
                ))
            }
            "rwlock_guard_deref" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let Ty::Ref(_, inner) = &recv_ty else {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!("expected RwLock guard reference, found '{recv_ty}'"),
                    ));
                };
                let Ty::Adt(name, targs) = inner.as_ref() else {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!("expected RwLock guard reference, found '{recv_ty}'"),
                    ));
                };
                if !matches!(
                    builtin_concurrency_adt(self.world, name),
                    Some("RwLockReadGuard" | "RwLockWriteGuard")
                ) {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!("expected RwLock guard reference, found '{recv_ty}'"),
                    ));
                }
                Ok(self.value(
                    targs[0].clone().reference(false),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RwLockGuardDeref), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Condvar
            // ---------------------------------------------------------------
            "condvar_new" => {
                arity(args.len(), 0, span)?;
                let (adt, _) = self.sync_expected_adt(expected, "Condvar", span)?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::CondvarNew), vec![]),
                    span,
                ))
            }
            "condvar_wait" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Condvar", false, span)?;
                let guard = self.expr(&args[1].1, None)?;
                let guard_ty = self.ty(guard);
                self.sync_expect_adt(&guard_ty, "MutexGuard", args[1].1.span)?;
                Ok(self.value(
                    guard_ty,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::CondvarWait), vec![recv, guard]),
                    span,
                ))
            }
            "condvar_wait_timeout_ms" => {
                arity(args.len(), 3, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Condvar", false, span)?;
                let guard = self.expr(&args[1].1, None)?;
                let guard_ty = self.ty(guard);
                self.sync_expect_adt(&guard_ty, "MutexGuard", args[1].1.span)?;
                let u64_ty = Ty::Int(Int {
                    signed: false,
                    bits: 64,
                });
                let ms = self.expr(&args[2].1, Some(&u64_ty))?;
                Ok(self.value(
                    Ty::Tuple(vec![guard_ty, Ty::Bool]),
                    Rvalue::Builtin(
                        Builtin::Sync(SyncOp::CondvarWaitTimeoutMs),
                        vec![recv, guard, ms],
                    ),
                    span,
                ))
            }
            "condvar_notify_one" | "condvar_notify_all" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Condvar", false, span)?;
                let op = if method == "condvar_notify_one" {
                    SyncOp::CondvarNotifyOne
                } else {
                    SyncOp::CondvarNotifyAll
                };
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Sync(op), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Barrier
            // ---------------------------------------------------------------
            "barrier_new" => {
                arity(args.len(), 1, span)?;
                let (adt, _) = self.sync_expected_adt(expected, "Barrier", span)?;
                let count = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::BarrierNew), vec![count]),
                    span,
                ))
            }
            "barrier_wait" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, _) = self.sync_expect_ref_adt(&recv_ty, "Barrier", false, span)?;
                let res_ty = Ty::adt(&sibling_adt(&adt, "BarrierWaitResult"), vec![]);
                Ok(self.value(
                    res_ty,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::BarrierWait), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Semaphore
            // ---------------------------------------------------------------
            "semaphore_new" => {
                arity(args.len(), 1, span)?;
                let (adt, _) = self.sync_expected_adt(expected, "Semaphore", span)?;
                let initial = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::SemaphoreNew), vec![initial]),
                    span,
                ))
            }
            "semaphore_acquire" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, _) = self.sync_expect_ref_adt(&recv_ty, "Semaphore", false, span)?;
                let permit_ty = Ty::adt(&sibling_adt(&adt, "SemaphorePermit"), vec![]);
                Ok(self.value(
                    permit_ty,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::SemaphoreAcquire), vec![recv]),
                    span,
                ))
            }
            "semaphore_try_acquire" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, _) = self.sync_expect_ref_adt(&recv_ty, "Semaphore", false, span)?;
                let permit_ty = Ty::adt(&sibling_adt(&adt, "SemaphorePermit"), vec![]);
                Ok(self.value(
                    Ty::option(permit_ty),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::SemaphoreTryAcquire), vec![recv]),
                    span,
                ))
            }
            "semaphore_acquire_timeout_ms" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, _) = self.sync_expect_ref_adt(&recv_ty, "Semaphore", false, span)?;
                let u64_ty = Ty::Int(Int {
                    signed: false,
                    bits: 64,
                });
                let ms = self.expr(&args[1].1, Some(&u64_ty))?;
                let permit_ty = Ty::adt(&sibling_adt(&adt, "SemaphorePermit"), vec![]);
                Ok(self.value(
                    Ty::option(permit_ty),
                    Rvalue::Builtin(
                        Builtin::Sync(SyncOp::SemaphoreAcquireTimeoutMs),
                        vec![recv, ms],
                    ),
                    span,
                ))
            }
            "semaphore_release" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Semaphore", false, span)?;
                let permits = self.expr(&args[1].1, Some(&Ty::USIZE))?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::SemaphoreRelease), vec![recv, permits]),
                    span,
                ))
            }
            "semaphore_available" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Semaphore", false, span)?;
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::SemaphoreAvailable), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Once / OnceLock
            // ---------------------------------------------------------------
            "once_new" => {
                arity(args.len(), 0, span)?;
                let (adt, _) = self.sync_expected_adt(expected, "Once", span)?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceNew), vec![]),
                    span,
                ))
            }
            "once_call_once" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Once", false, span)?;
                let func = self.expr(&args[1].1, None)?;
                let func_ty = self.ty(func);
                let (_, sig) = self.call_signature(&func_ty, args[1].1.span)?;
                let Ty::Fn(ref inputs, ref output) = sig else {
                    unreachable!()
                };
                if !inputs.is_empty() || **output != Ty::Unit {
                    return Err(Diagnostic::new(
                        "E0301",
                        args[1].1.span,
                        format!("Once.call_once expects fn() -> (), found '{sig}'"),
                    ));
                }
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceCallOnce), vec![recv, func]),
                    span,
                ))
            }
            "once_is_completed" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "Once", false, span)?;
                Ok(self.value(
                    Ty::Bool,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceIsCompleted), vec![recv]),
                    span,
                ))
            }
            "oncelock_new" => {
                arity(args.len(), 0, span)?;
                let (adt, targs) = self.sync_expected_adt(expected, "OnceLock", span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceLockNew), vec![]),
                    span,
                ))
            }
            "oncelock_get" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "OnceLock", false, span)?;
                Ok(self.value(
                    Ty::option(targs[0].clone().reference(false)),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceLockGet), vec![recv]),
                    span,
                ))
            }
            "oncelock_set" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "OnceLock", false, span)?;
                let val = self.expr(&args[1].1, Some(&targs[0]))?;
                Ok(self.value(
                    Ty::result(Ty::Unit, targs[0].clone()),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceLockSet), vec![recv, val]),
                    span,
                ))
            }
            "oncelock_get_or_init" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "OnceLock", false, span)?;
                let func = self.expr(&args[1].1, None)?;
                let func_ty = self.ty(func);
                let (_, sig) = self.call_signature(&func_ty, args[1].1.span)?;
                let Ty::Fn(ref inputs, ref output) = sig else {
                    unreachable!()
                };
                if !inputs.is_empty() {
                    return Err(Diagnostic::new(
                        "E0301",
                        args[1].1.span,
                        format!(
                            "OnceLock.get_or_init expects a zero-argument callable, found '{sig}'"
                        ),
                    ));
                }
                self.inf.unify(&targs[0], output, args[1].1.span)?;
                Ok(self.value(
                    targs[0].clone().reference(false),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceLockGetOrInit), vec![recv, func]),
                    span,
                ))
            }
            "oncelock_into_inner" => {
                arity(args.len(), 1, span)?;
                let ol = self.expr(&args[0].1, None)?;
                let ol_ty = self.ty(ol);
                let (_, targs) = self.sync_expect_adt(&ol_ty, "OnceLock", span)?;
                Ok(self.value(
                    Ty::option(targs[0].clone()),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceLockIntoInner), vec![ol]),
                    span,
                ))
            }
            "oncelock_is_initialized" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.sync_expect_ref_adt(&recv_ty, "OnceLock", false, span)?;
                Ok(self.value(
                    Ty::Bool,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::OnceLockIsInitialized), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Cell / RefCell
            // ---------------------------------------------------------------
            "cell_new" => {
                arity(args.len(), 1, span)?;
                let (adt, targs) = self.sync_expected_adt(expected, "Cell", span)?;
                let elem = targs.first().ok_or_else(|| {
                    Diagnostic::new("E0301", span, "Cell requires 1 type argument")
                })?;
                let val = self.expr(&args[0].1, Some(elem))?;
                Ok(self.value(
                    Ty::adt(&adt, vec![elem.clone()]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::CellNew), vec![val]),
                    span,
                ))
            }
            "cell_get" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "Cell", false, span)?;
                if !self.world.copy(&targs[0]) {
                    return Err(Diagnostic::new(
                        "E0501",
                        span,
                        format!("Cell.get requires Copy, but '{}' is not Copy", targs[0]),
                    ));
                }
                Ok(self.value(
                    targs[0].clone(),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::CellGet), vec![recv]),
                    span,
                ))
            }
            "cell_set" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "Cell", false, span)?;
                let val = self.expr(&args[1].1, Some(&targs[0]))?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::CellSet), vec![recv, val]),
                    span,
                ))
            }
            "refcell_new" => {
                arity(args.len(), 1, span)?;
                let (adt, targs) = self.sync_expected_adt(expected, "RefCell", span)?;
                let elem = targs.first().ok_or_else(|| {
                    Diagnostic::new("E0301", span, "RefCell requires 1 type argument")
                })?;
                let val = self.expr(&args[0].1, Some(elem))?;
                Ok(self.value(
                    Ty::adt(&adt, vec![elem.clone()]),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::RefCellNew), vec![val]),
                    span,
                ))
            }
            "refcell_borrow" | "refcell_borrow_mut" => {
                arity(args.len(), 2, span)?;
                let is_mut = method == "refcell_borrow_mut";
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, targs) = self.sync_expect_ref_adt(&recv_ty, "RefCell", false, span)?;
                let func = self.expr(&args[1].1, None)?;
                let func_ty = self.ty(func);
                let (_, sig) = self.call_signature(&func_ty, args[1].1.span)?;
                let Ty::Fn(ref inputs, ref output) = sig else {
                    unreachable!()
                };
                if inputs.len() != 1 {
                    return Err(Diagnostic::new(
                        "E0301",
                        args[1].1.span,
                        format!("RefCell borrow expects a 1-argument callable, found '{sig}'"),
                    ));
                }
                let want_arg = targs[0].clone().reference(is_mut);
                self.inf.unify(&want_arg, &inputs[0], args[1].1.span)?;
                let op = if is_mut {
                    SyncOp::RefCellBorrowMut
                } else {
                    SyncOp::RefCellBorrow
                };
                Ok(self.value(
                    (**output).clone(),
                    Rvalue::Builtin(Builtin::Sync(op), vec![recv, func]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Atomics & fences
            // ---------------------------------------------------------------
            "atomic_fence" | "atomic_compiler_fence" => {
                arity(args.len(), 1, span)?;
                let order = self.sync_expect_ordering(&args[0].1)?;
                let op = if method == "atomic_fence" {
                    SyncOp::AtomicFence
                } else {
                    SyncOp::AtomicCompilerFence
                };
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Sync(op), vec![order]),
                    span,
                ))
            }
            "atomic_new" => {
                arity(args.len(), 1, span)?;
                let Some(Ty::Adt(name, targs)) = expected.map(|t| self.inf.resolve(t)) else {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        "cannot infer atomic target type",
                    ));
                };
                let Some(kind) = builtin_concurrency_adt(self.world, &name) else {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!("expected an atomic type, found '{name}'"),
                    ));
                };
                let elem = atomic_elem_ty(kind, &targs, span)?;
                let val = self.expr(&args[0].1, Some(&elem))?;
                Ok(self.value(
                    Ty::adt(&name, targs),
                    Rvalue::Builtin(Builtin::Sync(SyncOp::AtomicNew), vec![val]),
                    span,
                ))
            }
            "atomic_load" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, elem) = self.sync_expect_atomic_ref(&recv_ty, span)?;
                let order = self.sync_expect_ordering(&args[1].1)?;
                Ok(self.value(
                    elem,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::AtomicLoad), vec![recv, order]),
                    span,
                ))
            }
            "atomic_store" => {
                arity(args.len(), 3, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, elem) = self.sync_expect_atomic_ref(&recv_ty, span)?;
                let val = self.expr(&args[1].1, Some(&elem))?;
                let order = self.sync_expect_ordering(&args[2].1)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::AtomicStore), vec![recv, val, order]),
                    span,
                ))
            }
            "atomic_swap" => {
                arity(args.len(), 3, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, elem) = self.sync_expect_atomic_ref(&recv_ty, span)?;
                let val = self.expr(&args[1].1, Some(&elem))?;
                let order = self.sync_expect_ordering(&args[2].1)?;
                Ok(self.value(
                    elem,
                    Rvalue::Builtin(Builtin::Sync(SyncOp::AtomicSwap), vec![recv, val, order]),
                    span,
                ))
            }
            "atomic_compare_exchange" | "atomic_compare_exchange_weak" => {
                arity(args.len(), 5, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (_, elem) = self.sync_expect_atomic_ref(&recv_ty, span)?;
                let current = self.expr(&args[1].1, Some(&elem))?;
                let new_val = self.expr(&args[2].1, Some(&elem))?;
                let succ = self.sync_expect_ordering(&args[3].1)?;
                let fail = self.sync_expect_ordering(&args[4].1)?;
                let op = if method == "atomic_compare_exchange" {
                    SyncOp::AtomicCompareExchange
                } else {
                    SyncOp::AtomicCompareExchangeWeak
                };
                Ok(self.value(
                    Ty::result(elem.clone(), elem),
                    Rvalue::Builtin(Builtin::Sync(op), vec![recv, current, new_val, succ, fail]),
                    span,
                ))
            }
            "atomic_fetch_add" | "atomic_fetch_sub" | "atomic_fetch_and" | "atomic_fetch_or"
            | "atomic_fetch_xor" | "atomic_fetch_min" | "atomic_fetch_max" => {
                arity(args.len(), 3, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (kind, elem) = self.sync_expect_atomic_ref(&recv_ty, span)?;
                if !atomic_is_int(kind) {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!("'{method}' is only supported on integer atomics"),
                    ));
                }
                let val = self.expr(&args[1].1, Some(&elem))?;
                let order = self.sync_expect_ordering(&args[2].1)?;
                let op = match method {
                    "atomic_fetch_add" => SyncOp::AtomicFetchAdd,
                    "atomic_fetch_sub" => SyncOp::AtomicFetchSub,
                    "atomic_fetch_and" => SyncOp::AtomicFetchAnd,
                    "atomic_fetch_or" => SyncOp::AtomicFetchOr,
                    "atomic_fetch_xor" => SyncOp::AtomicFetchXor,
                    "atomic_fetch_min" => SyncOp::AtomicFetchMin,
                    _ => SyncOp::AtomicFetchMax,
                };
                Ok(self.value(
                    elem,
                    Rvalue::Builtin(Builtin::Sync(op), vec![recv, val, order]),
                    span,
                ))
            }
            _ => Err(unknown(method, span)),
        }
    }
}
