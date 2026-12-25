//! Target-independent checking and explicit control-flow IR.
mod check;
pub(crate) mod infer;
pub mod mir;
mod prelude;
pub mod resolve;
pub mod types;
pub use check::{CheckSession, check, check_with_workers};
pub use mir::Program;
pub use resolve::{Config, Layer, World};
pub mod async_lower;
pub mod borrowck;
pub mod cleanup;
pub mod concurrency;
pub mod constants;
pub mod coverage;
pub mod data;
pub mod eval;
mod ffi;
pub mod interpreter;
pub mod layout;
pub mod target;
pub mod traits;

mod traits_parameters;
