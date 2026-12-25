//! Optional, process-local phase census. Times are inclusive and can overlap
//! both across threads and within a nesting tree. No clock reads in normal builds.
#[cfg(not(feature = "profile"))]
mod imp {
    pub struct Scope;
    impl Drop for Scope {
        #[inline(always)]
        fn drop(&mut self) {}
    }
    #[inline(always)]
    pub fn scope(_: &'static str) -> Scope {
        Scope
    }
    #[inline(always)]
    pub fn count(_: &'static str, _: u64) {}
    #[inline(always)]
    pub fn finish() {}
}

#[cfg(feature = "profile")]
mod imp {
    use std::{collections::BTreeMap, sync::Mutex, time::Instant};
    #[derive(Default)]
    struct Metrics {
        phases: BTreeMap<&'static str, (u64, u64)>,
        counters: BTreeMap<&'static str, u64>,
    }
    static METRICS: Mutex<Metrics> = Mutex::new(Metrics {
        phases: BTreeMap::new(),
        counters: BTreeMap::new(),
    });
    pub struct Scope(&'static str, Instant);
    pub fn scope(name: &'static str) -> Scope {
        Scope(name, Instant::now())
    }
    impl Drop for Scope {
        fn drop(&mut self) {
            let ns = self.1.elapsed().as_nanos() as u64;
            let mut guard = METRICS.lock().unwrap();
            let entry = guard.phases.entry(self.0).or_default();
            entry.0 += 1;
            entry.1 += ns;
        }
    }
    pub fn count(name: &'static str, n: u64) {
        *METRICS.lock().unwrap().counters.entry(name).or_default() += n;
    }
    /// Write once, after compilation. Never mix profile data with diagnostics.
    pub fn finish() {
        if let Some(path) = std::env::var_os("TEP_PROFILE") {
            let guard = METRICS.lock().unwrap();
            let json = serde_json::json!({
                "calls_and_inclusive_ns": guard.phases, "counters": guard.counters,
            });
            if let Err(e) = std::fs::write(&path, json.to_string()) {
                eprintln!("could not write compiler profile {path:?}: {e}");
            }
        }
    }
}
pub use imp::*;
