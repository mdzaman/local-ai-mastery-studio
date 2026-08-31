//! The provider registry: one place the doctor, daemon and CLI enumerate all
//! manageable components.

use crate::docker::DockerProvider;
use crate::lmstudio::LmStudioProvider;
use crate::ollama::OllamaProvider;
use crate::toolchain::{ToolProvider, XcodeCltProvider, TOOLS};
use crate::uv_python::UvProvider;
use crate::ComponentProvider;

pub fn all_providers() -> Vec<Box<dyn ComponentProvider>> {
    let mut v: Vec<Box<dyn ComponentProvider>> = vec![
        Box::new(DockerProvider),
        Box::new(OllamaProvider::default()),
        Box::new(LmStudioProvider::default()),
        Box::new(UvProvider),
        Box::new(XcodeCltProvider),
    ];
    for t in TOOLS {
        v.push(Box::new(ToolProvider(t)));
    }
    v
}

pub fn provider(component_id: &str) -> Option<Box<dyn ComponentProvider>> {
    all_providers()
        .into_iter()
        .find(|p| p.component_id() == component_id)
}
