//! Only persistent clients retain a semantic snapshot. A workspace worker
//! already owns one of the build's slots, so avoid nesting thread pools.
use std::cell::{Cell, RefCell};
use tep_compiler::{CheckSession, Config, Program, check_with_workers};
use tep_frontend::{Diagnostic, ast::Module};

thread_local! {
    static SESSION: RefCell<Option<CheckSession>> = const { RefCell::new(None) };
    static WORKSPACE_WORKER: Cell<bool> = const { Cell::new(false) };
}

pub fn enable() {
    SESSION.set(Some(CheckSession::default()));
}

pub fn workspace_worker() {
    WORKSPACE_WORKER.set(true);
}

pub fn check(module: Module, config: Config) -> Result<Program, Vec<Diagnostic>> {
    SESSION.with_borrow_mut(|state| {
        if let Some(session) = state {
            session.check(module, config)
        } else {
            let workers = if WORKSPACE_WORKER.get() {
                1
            } else {
                std::env::var("TEP_THREADS")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0)
            };
            check_with_workers(module, config, workers)
        }
    })
}
