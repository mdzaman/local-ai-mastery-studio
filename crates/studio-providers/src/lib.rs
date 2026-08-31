//! Component and runtime providers.
//!
//! Each provider knows how to detect, verify, and (where safe) manage one
//! component: Docker, Ollama, LM Studio, uv/Python, and the developer
//! toolchain. Verification is layered: `detect` is cheap and read-only,
//! `verify` runs the full check battery the release gate demands.

pub mod docker;
pub mod lmstudio;
pub mod modelfit;
pub mod ollama;
pub mod registry;
pub mod toolchain;
pub mod uv_python;

use studio_core::component::ComponentReport;

/// A provider for one manageable component.
pub trait ComponentProvider: Send + Sync {
    fn component_id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    /// Cheap, read-only presence/health detection.
    fn detect(&self) -> ComponentReport;
    /// The full verification battery. May create and destroy scratch
    /// resources (e.g. a hello-world container) but must clean up after itself.
    fn verify(&self) -> ComponentReport {
        self.detect()
    }
}
