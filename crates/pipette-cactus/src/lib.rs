//! End-to-end latency for a model running on Cactus, with Pipette's measurement
//! code.
//!
//! Public entry: `run`. Only the `ffi` module needs Cactus, and it exists only
//! on Android; elsewhere `run` says so.

mod cloud;
mod engine;
mod execute;
#[cfg(target_os = "android")]
mod ffi;
mod reply;
mod start_token;

pub use execute::run;
