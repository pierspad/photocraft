//! Optional local subject selection. Model and runtime bytes are fetched only by an explicit install command.
//! App integration is Rust; ONNX Runtime and its WebGPU plugin are native, permissively licensed libraries.
//! Inference is offline. Source and pinned model provenance: `docs/local-subject-selection.md`.
#[cfg(not(target_arch = "wasm32"))]
mod bundle;
#[cfg(not(target_arch = "wasm32"))]
mod install;
#[cfg(not(target_arch = "wasm32"))]
mod native_assets;
#[cfg(not(target_arch = "wasm32"))]
mod runtime;
mod store;
#[cfg(not(target_arch = "wasm32"))]
mod worker;
#[cfg(not(target_arch = "wasm32"))]
pub use bundle::{bundle_status, bundle_status_for, install_bundle, install_bundle_with_commit, install_model_bundle};
#[cfg(not(target_arch = "wasm32"))]
pub use install::remove;
#[cfg(not(target_arch = "wasm32"))]
pub use runtime::{Inference, Runtime};
#[cfg(not(target_arch = "wasm32"))]
pub use runtime::{SIDE, WORKER_FLAG};
use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
pub use store::persist_model;
pub use store::{Model, disable_models, model_path, models_dir, models_disabled, selected_model};
#[cfg(not(target_arch = "wasm32"))]
pub use worker::worker_main;
pub type Cancel<'a> = &'a dyn Fn() -> bool;
#[derive(Debug, Clone, PartialEq)]
pub enum MlError {
    Cancelled,
    TimedOut,
    Download(String),
    Backend(String),
    BadInput(String),
    Unsupported,
}
impl fmt::Display for MlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("cancelled"),
            Self::TimedOut => f.write_str("subject selection exceeded its time budget"),
            Self::Download(s) | Self::Backend(s) | Self::BadInput(s) => f.write_str(s),
            Self::Unsupported => f.write_str("local subject models are unavailable on this platform"),
        }
    }
}
impl std::error::Error for MlError {}
