//! Target-independent checking and explicit control-flow IR.
mod check;
mod infer;
pub mod mir;
pub mod resolve;
pub mod types;
pub use check::check;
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
