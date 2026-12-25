//! Signature collection is the dependency barrier. Body checks read the
//! same immutable World. Publish only after restoring declaration order.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use tep_frontend::profile;

struct Job<'a> {
    name: &'a String,
    sig: &'a Signature,
    function: &'a Function,
    statements: &'a ast::Block,
    prelude: bool,
}

impl Job<'_> {
    fn check(&self, world: &World) -> DResult<Checked> {
        let _scope = profile::scope(if self.prelude {
            "prelude_body"
        } else {
            "user_body"
        });
        Checker::new(world, self.name, self.sig).function(self.function, self.statements)
    }
}

pub(super) fn bodies<'a>(
    world: &'a World,
    workers: usize,
    previous: Option<&queries::Queries>,
) -> Vec<(&'a String, DResult<Checked>)> {
    let mut jobs = Vec::new();
    let mut results = Vec::new();
    for (name, sig) in &world.functions {
        let prelude = name.starts_with("__core.") || world.builtin_methods.contains(name);
        if world.prevalidated && prelude {
            profile::count("validated_prelude_hits", 1);
            continue;
        }
        if let ItemKind::Function(f) = &world.items[name].kind
            && let Some(body) = &f.body
        {
            if let Some((syntax, checked)) = previous.and_then(|c| c.get(name))
                && syntax == body
            {
                results.push((name, Ok(checked.clone())));
                profile::count("body_hit", 1);
            } else {
                jobs.push(Job {
                    name,
                    sig,
                    function: f,
                    statements: body,
                    prelude,
                });
            }
        }
    }
    profile::count("body_miss", jobs.len() as u64);
    let limit = if cfg!(target_arch = "wasm32") || jobs.len() < 32 {
        1
    } else if workers != 0 {
        workers.clamp(1, 16)
    } else {
        std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4)
    };
    let count = limit.min(jobs.len().div_ceil(16)).max(1);
    let sorted = count == 1 && results.is_empty();
    if count == 1 {
        results.extend(jobs.iter().map(|j| (j.name, j.check(world))));
    } else {
        // A shared counter lets a worker that finished short bodies help on
        // longer groups. The caller drains any jobs if spawning fails.
        let next = AtomicUsize::new(0);
        let run = || {
            let mut out = Vec::new();
            loop {
                let start = next.fetch_add(4, Ordering::Relaxed);
                if start >= jobs.len() {
                    break;
                }
                for job in jobs[start..].iter().take(4) {
                    out.push((job.name, job.check(world)));
                }
            }
            out
        };
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 1..count {
                match std::thread::Builder::new()
                    .stack_size(16 * 1024 * 1024)
                    .spawn_scoped(scope, run)
                {
                    Ok(worker) => handles.push(worker),
                    Err(_) => break,
                }
            }
            profile::count("helpers", handles.len() as u64);
            results.extend(run());
            for handle in handles {
                results.extend(handle.join().expect("body checker panicked"));
            }
        });
    }
    if !sorted {
        results.sort_unstable_by_key(|(name, _)| *name);
    }
    results
}
