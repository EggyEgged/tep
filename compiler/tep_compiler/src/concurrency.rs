//! Structural, cycle-safe Send / Sync / 'static analysis and audited runtime marker table.
use crate::{World, types::Ty};
use std::collections::{BTreeMap, BTreeSet};

const MAX_DEPTH: usize = 96;
const MAX_VISITS: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Marker {
    Send,
    Sync,
}

impl Marker {
    fn name(self) -> &'static str {
        match self {
            Self::Send => "Send",
            Self::Sync => "Sync",
        }
    }
}

/// Strip a library mangling prefix (`__lib{id}_` or `__core.`) to recover the canonical ADT name.
/// User-module prefixes (`__m{id}_`) are intentionally preserved so user types cannot impersonate
/// audited runtime primitives.
pub fn canonical_adt_name(name: &str) -> &str {
    if let Some(rest) = name.strip_prefix("__lib")
        && let Some((id, tail)) = rest.split_once('_')
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
    {
        return tail;
    }
    if let Some(tail) = name.strip_prefix("__core.") {
        return tail;
    }
    name
}

// Root-module types are not mangled. Their spelling alone must never grant
// a runtime layout, destructor, dereference operation, or marker exemption.
fn trusted_adt(world: &World, name: &str) -> bool {
    !name.starts_with("__m")
        && world
            .defs
            .get(name)
            .is_none_or(|def| world.config.library_files.contains(&def.span.file))
}

/// Return the canonical name of a built-in concurrency/async ADT, stripping `__lib{id}_`
/// only when the declaration is absent (built-in) or came from `world.config.library_files`.
/// User-module prefixes (`__m{id}_`) are never treated as built-in primitives.
pub fn builtin_concurrency_adt(world: &World, name: &str) -> Option<&'static str> {
    if !trusted_adt(world, name) {
        return None;
    }
    match canonical_adt_name(name) {
        "Arc" => Some("Arc"),
        "Weak" => Some("Weak"),
        "Rc" => Some("Rc"),
        "Mutex" => Some("Mutex"),
        "MutexGuard" => Some("MutexGuard"),
        "RwLock" => Some("RwLock"),
        "RwLockReadGuard" => Some("RwLockReadGuard"),
        "RwLockWriteGuard" => Some("RwLockWriteGuard"),
        "Condvar" => Some("Condvar"),
        "Barrier" => Some("Barrier"),
        "BarrierWaitResult" => Some("BarrierWaitResult"),
        "Semaphore" => Some("Semaphore"),
        "SemaphorePermit" => Some("SemaphorePermit"),
        "Once" => Some("Once"),
        "OnceLock" => Some("OnceLock"),
        "AtomicBool" => Some("AtomicBool"),
        "AtomicI32" => Some("AtomicI32"),
        "AtomicI64" => Some("AtomicI64"),
        "AtomicU32" => Some("AtomicU32"),
        "AtomicU64" => Some("AtomicU64"),
        "AtomicIsize" => Some("AtomicIsize"),
        "AtomicUsize" => Some("AtomicUsize"),
        "AtomicPtr" => Some("AtomicPtr"),
        "Cell" => Some("Cell"),
        "RefCell" => Some("RefCell"),
        "JoinHandle" => Some("JoinHandle"),
        "ScopedJoinHandle" => Some("ScopedJoinHandle"),
        "Scope" => Some("Scope"),
        "ThreadId" => Some("ThreadId"),
        "Thread" => Some("Thread"),
        "ThreadPool" => Some("ThreadPool"),
        "LocalKey" => Some("LocalKey"),
        "Sender" => Some("Sender"),
        "Receiver" => Some("Receiver"),
        "OneshotSender" => Some("OneshotSender"),
        "OneshotReceiver" => Some("OneshotReceiver"),
        "BroadcastSender" => Some("BroadcastSender"),
        "BroadcastReceiver" => Some("BroadcastReceiver"),
        "Select" => Some("Select"),
        "Runtime" => Some("Runtime"),
        "Task" => Some("Task"),
        "CancellationToken" => Some("CancellationToken"),
        "AsyncMutex" => Some("AsyncMutex"),
        "AsyncMutexGuard" => Some("AsyncMutexGuard"),
        "AsyncSender" => Some("AsyncSender"),
        "AsyncReceiver" => Some("AsyncReceiver"),
        "ParPool" => Some("ParPool"),
        "Future" => Some("Future"),
        "LocalFuture" => Some("LocalFuture"),
        _ => None,
    }
}

struct Query<'a> {
    world: &'a World,
    active: BTreeSet<(Marker, Ty)>,
    memo: BTreeMap<(Marker, Ty), bool>,
    budget: usize,
}

impl Query<'_> {
    fn check(&mut self, marker: Marker, ty: &Ty, depth: usize, hit_cycle: &mut bool) -> bool {
        if depth == 0 || self.budget == 0 {
            *hit_cycle = true;
            return false;
        }
        self.budget -= 1;

        match ty {
            Ty::Const(_)
            | Ty::Unit
            | Ty::Never
            | Ty::Bool
            | Ty::Char
            | Ty::Int(_)
            | Ty::Float(_)
            | Ty::Str
            | Ty::Fn(..) => true,
            Ty::Raw(..) | Ty::Var(_) | Ty::Dyn(_) => false,
            Ty::Ref(mutable, inner) => {
                let need = match (marker, *mutable) {
                    (Marker::Send, true) => Marker::Send,
                    _ => Marker::Sync,
                };
                self.check(need, inner, depth - 1, hit_cycle)
            }
            Ty::Array(inner, _) | Ty::BoundArray(inner, _) | Ty::Slice(inner) => {
                self.check(marker, inner, depth - 1, hit_cycle)
            }
            Ty::Tuple(ts) => ts
                .iter()
                .all(|t| self.check(marker, t, depth - 1, hit_cycle)),
            Ty::Closure(env) => env
                .fields
                .iter()
                .all(|t| self.check(marker, t, depth - 1, hit_cycle)),
            Ty::Future(info) => match marker {
                Marker::Send => {
                    info.send && self.check(Marker::Send, &info.output, depth - 1, hit_cycle)
                }
                Marker::Sync => false,
            },
            Ty::Param(p) => self
                .world
                .traits
                .bounds
                .get(p)
                .is_some_and(|set| set.contains(marker.name())),
            Ty::Adt(name, args) => {
                let key = (marker, ty.clone());
                if let Some(&cached) = self.memo.get(&key) {
                    return cached;
                }
                if !self.active.insert(key.clone()) {
                    *hit_cycle = true;
                    return true;
                }
                let mut local_cycle = false;
                let result = self.check_adt(marker, ty, name, args, depth - 1, &mut local_cycle);
                self.active.remove(&key);
                if !local_cycle {
                    self.memo.insert(key, result);
                } else {
                    *hit_cycle = true;
                }
                result
            }
        }
    }

    fn check_adt(
        &mut self,
        marker: Marker,
        ty: &Ty,
        name: &str,
        args: &[Ty],
        depth: usize,
        hit_cycle: &mut bool,
    ) -> bool {
        let canon = canonical_adt_name(name);
        if trusted_adt(self.world, name)
            && let Some(ok) = self.audited_adt(marker, canon, args, depth, hit_cycle)
        {
            return ok;
        }
        if let Some((def, params)) = self.world.def(ty) {
            for field in def
                .fields
                .iter()
                .map(|m| &m.ty)
                .chain(def.variants.iter().flat_map(|v| &v.fields))
            {
                let resolved = field.substitute(&params);
                if !self.check(marker, &resolved, depth, hit_cycle) {
                    return false;
                }
            }
            return true;
        }
        // Fail closed for unknown opaque ADTs.
        false
    }

    fn audited_adt(
        &mut self,
        marker: Marker,
        canon: &str,
        args: &[Ty],
        depth: usize,
        hit_cycle: &mut bool,
    ) -> Option<bool> {
        let res = match canon {
            "String" | "IoError" | "AllocError" | "ParseIntError" | "RangeError" | "Ordering" => {
                args.is_empty()
            }
            "Box" | "Vec" | "VecIntoIter" | "Option" | "Result" => {
                args.iter().all(|a| self.check(marker, a, depth, hit_cycle))
            }
            "Arc" | "Weak" => {
                args.len() == 1
                    && self.check(Marker::Send, &args[0], depth, hit_cycle)
                    && self.check(Marker::Sync, &args[0], depth, hit_cycle)
            }
            "Mutex" | "AsyncMutex" => {
                args.len() == 1 && self.check(Marker::Send, &args[0], depth, hit_cycle)
            }
            "MutexGuard" | "RwLockReadGuard" | "RwLockWriteGuard" => match marker {
                Marker::Send => false,
                Marker::Sync => {
                    args.len() == 1 && self.check(Marker::Sync, &args[0], depth, hit_cycle)
                }
            },
            "AsyncMutexGuard" => match marker {
                Marker::Send => {
                    args.len() == 1 && self.check(Marker::Send, &args[0], depth, hit_cycle)
                }
                Marker::Sync => {
                    args.len() == 1 && self.check(Marker::Sync, &args[0], depth, hit_cycle)
                }
            },
            "RwLock" | "OnceLock" => match marker {
                Marker::Send => {
                    args.len() == 1 && self.check(Marker::Send, &args[0], depth, hit_cycle)
                }
                Marker::Sync => {
                    args.len() == 1
                        && self.check(Marker::Send, &args[0], depth, hit_cycle)
                        && self.check(Marker::Sync, &args[0], depth, hit_cycle)
                }
            },
            "Once" | "Condvar" | "Barrier" | "Semaphore" | "SemaphorePermit" | "AtomicBool"
            | "AtomicI32" | "AtomicI64" | "AtomicU32" | "AtomicU64" | "AtomicIsize"
            | "AtomicUsize" | "AtomicPtr" | "ThreadId" | "Thread" | "ThreadPool" | "ParPool"
            | "CancellationToken" | "BarrierWaitResult" => true,
            "Scope" | "LocalKey" => marker == Marker::Sync,
            // The same Runtime handle type can own a current-thread executor
            // with !Send tasks. Its worker threads use internal runtime refs.
            "Runtime" | "Rc" | "LocalFuture" => false,
            "Cell" | "RefCell" => match marker {
                Marker::Send => {
                    args.len() == 1 && self.check(Marker::Send, &args[0], depth, hit_cycle)
                }
                Marker::Sync => false,
            },
            "Sender" | "Receiver" | "OneshotSender" | "OneshotReceiver" | "BroadcastSender"
            | "BroadcastReceiver" | "AsyncSender" | "AsyncReceiver" => {
                args.len() == 1 && self.check(Marker::Send, &args[0], depth, hit_cycle)
            }
            "JoinHandle" | "ScopedJoinHandle" | "Task" => {
                args.len() == 1 && self.check(marker, &args[0], depth, hit_cycle)
            }
            "Future" => match marker {
                Marker::Send => {
                    args.len() == 1 && self.check(Marker::Send, &args[0], depth, hit_cycle)
                }
                Marker::Sync => false,
            },
            _ => return None,
        };
        Some(res)
    }
}

struct StaticQuery<'a> {
    world: &'a World,
    active: BTreeSet<Ty>,
    memo: BTreeMap<Ty, bool>,
    budget: usize,
}

impl StaticQuery<'_> {
    fn check(&mut self, ty: &Ty, depth: usize, hit_cycle: &mut bool) -> bool {
        if depth == 0 || self.budget == 0 {
            *hit_cycle = true;
            return false;
        }
        self.budget -= 1;

        match ty {
            Ty::Const(_)
            | Ty::Unit
            | Ty::Never
            | Ty::Bool
            | Ty::Char
            | Ty::Int(_)
            | Ty::Float(_)
            | Ty::Str
            | Ty::Fn(..)
            | Ty::Dyn(_) => true,
            Ty::Ref(..) | Ty::Var(_) => false,
            Ty::Raw(_, inner)
            | Ty::Array(inner, _)
            | Ty::BoundArray(inner, _)
            | Ty::Slice(inner) => self.check(inner, depth - 1, hit_cycle),
            Ty::Tuple(ts) => ts.iter().all(|t| self.check(t, depth - 1, hit_cycle)),
            Ty::Closure(env) => env
                .fields
                .iter()
                .all(|t| self.check(t, depth - 1, hit_cycle)),
            Ty::Future(info) => info.static_ && self.check(&info.output, depth - 1, hit_cycle),
            Ty::Param(p) => self
                .world
                .traits
                .bounds
                .get(p)
                .is_some_and(|set| set.contains("'static")),
            Ty::Adt(name, args) => {
                if let Some(&cached) = self.memo.get(ty) {
                    return cached;
                }
                if !self.active.insert(ty.clone()) {
                    *hit_cycle = true;
                    return true;
                }
                let mut local_cycle = false;
                let canon = if trusted_adt(self.world, name) {
                    canonical_adt_name(name)
                } else {
                    ""
                };
                let result = if is_non_static_builtin(canon) {
                    false
                } else if is_known_builtin_adt(canon) {
                    args.iter()
                        .all(|a| self.check(a, depth - 1, &mut local_cycle))
                } else if let Some((def, params)) = self.world.def(ty) {
                    def.fields
                        .iter()
                        .map(|m| &m.ty)
                        .chain(def.variants.iter().flat_map(|v| &v.fields))
                        .all(|field| {
                            self.check(&field.substitute(&params), depth - 1, &mut local_cycle)
                        })
                } else {
                    false
                };
                self.active.remove(ty);
                if !local_cycle {
                    self.memo.insert(ty.clone(), result);
                } else {
                    *hit_cycle = true;
                }
                result
            }
        }
    }
}

fn is_non_static_builtin(canon: &str) -> bool {
    matches!(
        canon,
        "MutexGuard"
            | "RwLockReadGuard"
            | "RwLockWriteGuard"
            | "AsyncMutexGuard"
            | "ScopedJoinHandle"
            | "Scope"
    )
}

fn is_known_builtin_adt(canon: &str) -> bool {
    matches!(
        canon,
        "String"
            | "IoError"
            | "AllocError"
            | "ParseIntError"
            | "RangeError"
            | "Ordering"
            | "Box"
            | "Vec"
            | "VecIntoIter"
            | "Option"
            | "Result"
            | "Arc"
            | "Weak"
            | "Rc"
            | "Mutex"
            | "AsyncMutex"
            | "RwLock"
            | "Condvar"
            | "Barrier"
            | "BarrierWaitResult"
            | "Semaphore"
            | "SemaphorePermit"
            | "Once"
            | "OnceLock"
            | "AtomicBool"
            | "AtomicI32"
            | "AtomicI64"
            | "AtomicU32"
            | "AtomicU64"
            | "AtomicIsize"
            | "AtomicUsize"
            | "AtomicPtr"
            | "Cell"
            | "RefCell"
            | "ThreadId"
            | "Thread"
            | "ThreadPool"
            | "ParPool"
            | "LocalKey"
            | "Sender"
            | "Receiver"
            | "OneshotSender"
            | "OneshotReceiver"
            | "BroadcastSender"
            | "BroadcastReceiver"
            | "Select"
            | "Runtime"
            | "Task"
            | "CancellationToken"
            | "AsyncSender"
            | "AsyncReceiver"
            | "JoinHandle"
            | "Future"
            | "LocalFuture"
    )
}

impl World {
    pub fn is_send(&self, t: &Ty) -> bool {
        let mut q = Query {
            world: self,
            active: BTreeSet::new(),
            memo: BTreeMap::new(),
            budget: MAX_VISITS,
        };
        let mut hit_cycle = false;
        q.check(Marker::Send, t, MAX_DEPTH, &mut hit_cycle)
    }

    pub fn is_sync(&self, t: &Ty) -> bool {
        let mut q = Query {
            world: self,
            active: BTreeSet::new(),
            memo: BTreeMap::new(),
            budget: MAX_VISITS,
        };
        let mut hit_cycle = false;
        q.check(Marker::Sync, t, MAX_DEPTH, &mut hit_cycle)
    }

    pub fn is_static_ty(&self, t: &Ty) -> bool {
        let mut q = StaticQuery {
            world: self,
            active: BTreeSet::new(),
            memo: BTreeMap::new(),
            budget: MAX_VISITS,
        };
        let mut hit_cycle = false;
        q.check(t, MAX_DEPTH, &mut hit_cycle)
    }
}
