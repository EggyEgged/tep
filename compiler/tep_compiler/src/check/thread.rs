//! Native multithreading (`std.thread`) host call checking and Send/Sync/'static enforcement.
use super::expr::arity;
use super::*;

impl Checker<'_> {
    pub(super) fn thread_host_call(
        &mut self,
        method: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        self.world.require(Layer::Std, span, "std.thread")?;
        if args.iter().any(|a| a.0.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "expected positional arguments",
            ));
        }
        let u64_ty = Ty::primitive("u64").unwrap();
        let spawn_err = Ty::adt(&self.world.canonical("SpawnError", span), vec![]);
        match method {
            "spawn" => {
                arity(args.len(), 1, span)?;
                let f = self.expr(&args[0].1, None)?;
                let f_ty = self.ty(f);
                let ret_ty = self.check_send_static_callable(&f_ty, span)?;
                let handle = Ty::adt(
                    &self.world.canonical("JoinHandle", span),
                    vec![ret_ty.clone()],
                );
                Ok(self.value(
                    Ty::result(handle, spawn_err),
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::Spawn), vec![f]),
                    span,
                ))
            }
            "spawn_named" => {
                arity(args.len(), 3, span)?;
                let f = self.expr(&args[0].1, None)?;
                let f_ty = self.ty(f);
                let ret_ty = self.check_send_static_callable(&f_ty, span)?;
                let stack_size = self.expr(&args[1].1, Some(&Ty::USIZE))?;
                let name = self.expr(&args[2].1, Some(&Ty::text()))?;
                let handle = Ty::adt(&self.world.canonical("JoinHandle", span), vec![ret_ty]);
                Ok(self.value(
                    Ty::result(handle, spawn_err),
                    Rvalue::Builtin(
                        Builtin::Thread(ThreadOp::SpawnNamed),
                        vec![f, stack_size, name],
                    ),
                    span,
                ))
            }
            "join" => {
                arity(args.len(), 1, span)?;
                let handle = self.expr(&args[0].1, None)?;
                let ret_ty = self.expect_thread_adt_val(handle, "JoinHandle", span)?;
                Ok(self.value(
                    ret_ty,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::Join), vec![handle]),
                    span,
                ))
            }
            "join_thread" => {
                arity(args.len(), 1, span)?;
                let handle = self.expr(&args[0].1, None)?;
                let _ = self.expect_thread_adt_ref(handle, "JoinHandle", span)?;
                let thread_ty = Ty::adt(&self.world.canonical("Thread", span), vec![]);
                Ok(self.value(
                    thread_ty,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::JoinThread), vec![handle]),
                    span,
                ))
            }
            "scope_new" => {
                arity(args.len(), 0, span)?;
                let scope_ty = Ty::adt(&self.world.canonical("Scope", span), vec![]);
                Ok(self.value(
                    scope_ty,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::ScopeNew), vec![]),
                    span,
                ))
            }
            "scope_spawn" => {
                arity(args.len(), 2, span)?;
                let scope = self.expr(&args[0].1, None)?;
                let _ = self.expect_thread_adt_ref(scope, "Scope", span)?;
                let f = self.expr(&args[1].1, None)?;
                let f_ty = self.ty(f);
                let (_, ret_ty) = self.zero_arg_callable(&f_ty, span)?;
                if !self.world.is_send(&f_ty) {
                    return Err(Diagnostic::new(
                        "E0505",
                        span,
                        format!("'{f_ty}' cannot be sent across threads"),
                    ));
                }
                if !self.world.is_send(&ret_ty) {
                    return Err(Diagnostic::new(
                        "E0505",
                        span,
                        format!(
                            "scoped thread return type '{ret_ty}' cannot be sent across threads"
                        ),
                    ));
                }
                if self.world.has_ref(&ret_ty) {
                    return Err(Diagnostic::new(
                        "E0411",
                        span,
                        "scoped thread return value cannot contain a borrow",
                    )
                    .help("return an owned value from the scoped thread"));
                }
                let handle = Ty::adt(
                    &self.world.canonical("ScopedJoinHandle", span),
                    vec![ret_ty],
                );
                Ok(self.value(
                    Ty::result(handle, spawn_err),
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::ScopeSpawn), vec![scope, f]),
                    span,
                ))
            }
            "scope_join" => {
                arity(args.len(), 1, span)?;
                let handle = self.expr(&args[0].1, None)?;
                let ret_ty = self.expect_thread_adt_val(handle, "ScopedJoinHandle", span)?;
                Ok(self.value(
                    ret_ty,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::ScopeJoin), vec![handle]),
                    span,
                ))
            }
            "scope_finish" => {
                arity(args.len(), 1, span)?;
                let scope = self.expr(&args[0].1, None)?;
                let _ = self.expect_thread_adt_val(scope, "Scope", span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::ScopeFinish), vec![scope]),
                    span,
                ))
            }
            "current_id" => {
                arity(args.len(), 0, span)?;
                Ok(self.value(
                    u64_ty,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::CurrentId), vec![]),
                    span,
                ))
            }
            "current_name" => {
                arity(args.len(), 0, span)?;
                Ok(self.value(
                    Ty::option(Ty::string()),
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::CurrentName), vec![]),
                    span,
                ))
            }
            "sleep_ms" => {
                arity(args.len(), 1, span)?;
                let ms = self.expr(&args[0].1, Some(&u64_ty))?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::SleepMs), vec![ms]),
                    span,
                ))
            }
            "sleep_ns" => {
                arity(args.len(), 1, span)?;
                let ns = self.expr(&args[0].1, Some(&u64_ty))?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::SleepNs), vec![ns]),
                    span,
                ))
            }
            "yield_now" => {
                arity(args.len(), 0, span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::YieldNow), vec![]),
                    span,
                ))
            }
            "available_parallelism" => {
                arity(args.len(), 0, span)?;
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::AvailableParallelism), vec![]),
                    span,
                ))
            }
            "park" => {
                arity(args.len(), 0, span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::Park), vec![]),
                    span,
                ))
            }
            "park_timeout_ms" => {
                arity(args.len(), 1, span)?;
                let ms = self.expr(&args[0].1, Some(&u64_ty))?;
                Ok(self.value(
                    Ty::Bool,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::ParkTimeoutMs), vec![ms]),
                    span,
                ))
            }
            "unpark" => {
                arity(args.len(), 1, span)?;
                let id = self.expr(&args[0].1, Some(&u64_ty))?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::Unpark), vec![id]),
                    span,
                ))
            }
            "tls_create" => {
                arity(args.len(), 1, span)?;
                let init = self.expr(&args[0].1, None)?;
                let f_ty = self.ty(init);
                let (cap, val_ty) = self.zero_arg_callable(&f_ty, span)?;
                if cap != "Fn" {
                    return Err(Diagnostic::new(
                        "E0501",
                        span,
                        format!("LocalKey initializer must satisfy Fn, closure requires {cap}"),
                    )
                    .help(
                        "avoid mutating or consuming captured values inside the TLS initializer",
                    ));
                }
                if !self.world.is_send(&f_ty) {
                    return Err(Diagnostic::new(
                        "E0505",
                        span,
                        format!("LocalKey initializer '{f_ty}' cannot be sent across threads"),
                    ));
                }
                if !self.world.is_sync(&f_ty) {
                    return Err(Diagnostic::new(
                        "E0505",
                        span,
                        format!("LocalKey initializer '{f_ty}' cannot be shared across threads"),
                    ));
                }
                if !self.world.is_static_ty(&f_ty) || self.world.has_ref(&f_ty) {
                    return Err(Diagnostic::new(
                        "E0411",
                        span,
                        "LocalKey initializer must be 'static and cannot borrow local data",
                    )
                    .help("move owned values into the initializer instead of borrowing"));
                }
                if !self.world.is_static_ty(&val_ty) || self.world.has_ref(&val_ty) {
                    return Err(Diagnostic::new(
                        "E0411",
                        span,
                        format!("LocalKey value type '{val_ty}' must be 'static"),
                    ));
                }
                let key_ty = Ty::adt(&self.world.canonical("LocalKey", span), vec![val_ty]);
                Ok(self.value(
                    key_ty,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::TlsCreate), vec![init]),
                    span,
                ))
            }
            "tls_release" => {
                arity(args.len(), 1, span)?;
                let key = self.expr(&args[0].1, None)?;
                self.expect_thread_adt_ref(key, "LocalKey", span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::TlsRelease), vec![key]),
                    span,
                ))
            }
            "tls_get" | "tls_get_mut" => {
                arity(args.len(), 1, span)?;
                let key = self.expr(&args[0].1, None)?;
                let val_ty = self.expect_thread_adt_ref(key, "LocalKey", span)?;
                let mutable = method == "tls_get_mut";
                Ok(self.value(
                    val_ty.reference(mutable),
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::TlsGet), vec![key]),
                    span,
                ))
            }
            "pool_new" => {
                arity(args.len(), 1, span)?;
                let num_threads = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                let pool_ty = Ty::adt(&self.world.canonical("ThreadPool", span), vec![]);
                Ok(self.value(
                    pool_ty,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::PoolNew), vec![num_threads]),
                    span,
                ))
            }
            "pool_execute" => {
                arity(args.len(), 2, span)?;
                let pool = self.expr(&args[0].1, None)?;
                let _ = self.expect_thread_adt_ref(pool, "ThreadPool", span)?;
                let f = self.expr(&args[1].1, None)?;
                let f_ty = self.ty(f);
                let ret_ty = self.check_send_static_callable(&f_ty, span)?;
                self.inf.unify(&Ty::Unit, &ret_ty, span)?;
                Ok(self.value(
                    Ty::result(Ty::Unit, spawn_err),
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::PoolExecute), vec![pool, f]),
                    span,
                ))
            }
            "pool_submit" => {
                arity(args.len(), 2, span)?;
                let pool = self.expr(&args[0].1, None)?;
                let _ = self.expect_thread_adt_ref(pool, "ThreadPool", span)?;
                let f = self.expr(&args[1].1, None)?;
                let f_ty = self.ty(f);
                let ret_ty = self.check_send_static_callable(&f_ty, span)?;
                let handle = Ty::adt(&self.world.canonical("JoinHandle", span), vec![ret_ty]);
                Ok(self.value(
                    Ty::result(handle, spawn_err),
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::PoolSubmit), vec![pool, f]),
                    span,
                ))
            }
            "pool_active" | "pool_queued" | "pool_threads" => {
                arity(args.len(), 1, span)?;
                let pool = self.expr(&args[0].1, None)?;
                let _ = self.expect_thread_adt_ref(pool, "ThreadPool", span)?;
                let op = match method {
                    "pool_active" => ThreadOp::PoolActive,
                    "pool_queued" => ThreadOp::PoolQueued,
                    _ => ThreadOp::PoolThreads,
                };
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Thread(op), vec![pool]),
                    span,
                ))
            }
            "pool_shutdown" => {
                arity(args.len(), 1, span)?;
                let pool = self.expr(&args[0].1, None)?;
                let _ = self.expect_thread_adt_ref(pool, "ThreadPool", span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Thread(ThreadOp::PoolShutdown), vec![pool]),
                    span,
                ))
            }
            _ => Err(unknown(method, span)),
        }
    }

    fn zero_arg_callable(&self, ty: &Ty, span: Span) -> DResult<(&'static str, Ty)> {
        match ty {
            Ty::Fn(inputs, out) => {
                if !inputs.is_empty() {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!(
                            "expected a zero-argument callable, found {} arguments",
                            inputs.len()
                        ),
                    ));
                }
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
                if !inputs.is_empty() {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!(
                            "expected a zero-argument closure, found {} arguments",
                            inputs.len()
                        ),
                    ));
                }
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
                if !inputs.is_empty() {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!(
                            "expected a zero-argument callable, found {} arguments",
                            inputs.len()
                        ),
                    ));
                }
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
                format!("value of type '{ty}' is not a zero-argument callable"),
            )),
        }
    }

    fn check_send_static_callable(&self, f_ty: &Ty, span: Span) -> DResult<Ty> {
        let (_, ret_ty) = self.zero_arg_callable(f_ty, span)?;
        if !self.world.is_send(f_ty) {
            return Err(Diagnostic::new(
                "E0505",
                span,
                format!("'{f_ty}' cannot be sent across threads"),
            ));
        }
        if !self.world.is_send(&ret_ty) {
            return Err(Diagnostic::new(
                "E0505",
                span,
                format!("thread return type '{ret_ty}' cannot be sent across threads"),
            ));
        }
        if !self.world.is_static_ty(f_ty) || self.world.has_ref(f_ty) {
            return Err(Diagnostic::new(
                "E0411",
                span,
                "spawned thread closure must be 'static and cannot borrow local data",
            )
            .help("use 'move ||' to move owned values into the thread, or use thread.scope"));
        }
        if !self.world.is_static_ty(&ret_ty) || self.world.has_ref(&ret_ty) {
            return Err(Diagnostic::new(
                "E0411",
                span,
                format!("thread return type '{ret_ty}' must be 'static and cannot contain borrows"),
            ));
        }
        Ok(ret_ty)
    }

    fn expect_thread_adt_val(&self, id: Local, kind: &str, span: Span) -> DResult<Ty> {
        let ty = self.ty(id);
        let Ty::Adt(name, args) = &ty else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '{kind}', found '{ty}'"),
            ));
        };
        if crate::concurrency::builtin_concurrency_adt(self.world, name) != Some(kind) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '{kind}', found '{ty}'"),
            ));
        }
        Ok(args.first().cloned().unwrap_or(Ty::Unit))
    }

    fn expect_thread_adt_ref(&self, id: Local, kind: &str, span: Span) -> DResult<Ty> {
        let ty = self.ty(id);
        let Ty::Ref(_, inner) = &ty else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '&{kind}', found '{ty}'"),
            ));
        };
        let Ty::Adt(name, args) = inner.as_ref() else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '&{kind}', found '{ty}'"),
            ));
        };
        if crate::concurrency::builtin_concurrency_adt(self.world, name) != Some(kind) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '&{kind}', found '{ty}'"),
            ));
        }
        Ok(args.first().cloned().unwrap_or(Ty::Unit))
    }
}
