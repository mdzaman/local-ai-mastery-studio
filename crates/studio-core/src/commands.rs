//! The typed command boundary (ADR 0002).
//!
//! Every privileged operation in the product is a variant here. The frontend,
//! lab recipes and Ask Studio can only *name* a command and supply typed
//! arguments; nothing outside this crate turns strings into processes. Each
//! variant renders a human-readable preview so the UI always shows what will
//! run before it runs.

use serde::{Deserialize, Serialize};
use studio_platform::process::{resolve_binary, run, CommandSpec, CommandTranscript};

/// Binaries Studio is allowed to invoke, with their canonical locations.
/// A binary not in this table cannot be executed through any code path.
pub fn binary_allowlist(name: &str) -> Option<String> {
    match name {
        "docker" => resolve_binary(
            "docker",
            &[
                "/usr/local/bin/docker",
                "/opt/homebrew/bin/docker",
                "/Applications/Docker.app/Contents/Resources/bin/docker",
            ],
        ),
        "ollama" => resolve_binary(
            "ollama",
            &[
                "/usr/local/bin/ollama",
                "/opt/homebrew/bin/ollama",
                "/Applications/Ollama.app/Contents/Resources/ollama",
            ],
        ),
        "lms" => resolve_binary(
            "lms",
            &[&format!(
                "{}/.lmstudio/bin/lms",
                std::env::var("HOME").unwrap_or_default()
            )],
        ),
        "git" => resolve_binary("git", &["/usr/bin/git", "/opt/homebrew/bin/git"]),
        "brew" => resolve_binary("brew", &["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]),
        "uv" => resolve_binary(
            "uv",
            &[
                "/opt/homebrew/bin/uv",
                &format!(
                    "{}/.local/bin/uv",
                    std::env::var("HOME").unwrap_or_default()
                ),
                "/usr/local/bin/uv",
            ],
        ),
        "python3" => resolve_binary(
            "python3",
            &["/opt/homebrew/bin/python3", "/usr/bin/python3"],
        ),
        "node" => resolve_binary("node", &[]),
        "cargo" => resolve_binary(
            "cargo",
            &[&format!(
                "{}/.cargo/bin/cargo",
                std::env::var("HOME").unwrap_or_default()
            )],
        ),
        "xcode-select" => resolve_binary("xcode-select", &["/usr/bin/xcode-select"]),
        "sw_vers" => resolve_binary("sw_vers", &["/usr/bin/sw_vers"]),
        "open" => resolve_binary("open", &["/usr/bin/open"]),
        "curl" => resolve_binary("curl", &["/usr/bin/curl"]),
        _ => None,
    }
}

/// Every executable operation in the product. Adding a capability means adding
/// a variant and its handler here, where it is reviewable.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum StudioCommand {
    /// Probe a binary's version: `<binary> <version_flag>`.
    ProbeVersion {
        binary: String,
        version_flag: String,
    },
    /// docker info / compose version / container lifecycle for verification.
    DockerInfo,
    DockerComposeVersion,
    DockerRunHelloWorld,
    DockerCleanupVerification,
    /// Open an official installer page in the user's default browser.
    OpenOfficialUrl {
        url: String,
    },
    /// Ollama lifecycle helpers (API probes live in the providers crate).
    OllamaListModels,
    /// Git clone into a Studio-managed workspace (https only).
    GitCloneWorkspace {
        repo_url: String,
        dest_rel: String,
    },
    /// Create a uv-managed Python environment inside a workspace.
    UvCreateEnv {
        workspace_rel: String,
        python: String,
    },
    /// Run a Python script that is part of a signed lab recipe, inside its
    /// workspace env. The script path is relative to the workspace root.
    UvRunScript {
        workspace_rel: String,
        script_rel: String,
        args: Vec<String>,
        timeout_secs: u64,
    },
    /// Compose stack lifecycle. `stack_id` resolves through the stack
    /// allowlist to a repo-managed compose file; env carries broker-resolved
    /// ports and Keychain-sourced secrets.
    ComposeUp {
        stack_id: String,
        env: Vec<(String, String)>,
    },
    ComposeDown {
        stack_id: String,
        env: Vec<(String, String)>,
        remove_volumes: bool,
    },
    ComposePs {
        stack_id: String,
        env: Vec<(String, String)>,
    },
    ComposeLogs {
        stack_id: String,
        env: Vec<(String, String)>,
        service: String,
        tail: u32,
    },
}

/// Compose stacks Studio may manage. Anything else is refused.
pub const STACK_ALLOWLIST: &[(&str, &str)] = &[
    ("core-services", "compose/core-services.yml"),
    ("observability", "compose/observability.yml"),
];

fn stack_file(stack_id: &str) -> Result<&'static str, CommandError> {
    STACK_ALLOWLIST
        .iter()
        .find(|(id, _)| *id == stack_id)
        .map(|(_, f)| *f)
        .ok_or_else(|| CommandError::StackNotAllowed(stack_id.to_string()))
}

/// Official installer URLs surfaced by OpenOfficialUrl. Only these may be
/// opened; an arbitrary URL through the command boundary is refused.
pub const OFFICIAL_URLS: &[&str] = &[
    "https://www.docker.com/products/docker-desktop/",
    "https://ollama.com/download",
    "https://lmstudio.ai/download",
    "https://docs.astral.sh/uv/getting-started/installation/",
    "https://brew.sh",
    "https://git-scm.com/download/mac",
    "https://www.python.org/downloads/",
    "https://nodejs.org/en/download",
    "https://developer.apple.com/xcode/resources/",
];

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("binary {0:?} is not in the allowlist or not installed")]
    BinaryUnavailable(String),
    #[error("URL {0:?} is not an official installer URL")]
    UrlNotAllowed(String),
    #[error("path {0:?} escapes the managed workspace root")]
    PathEscapes(String),
    #[error("only https git URLs are allowed, got {0:?}")]
    GitUrlNotHttps(String),
    #[error("compose stack {0:?} is not in the stack allowlist")]
    StackNotAllowed(String),
    #[error(transparent)]
    Platform(#[from] studio_platform::PlatformError),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Join `rel` under `root`, refusing traversal outside root.
fn safe_join(root: &std::path::Path, rel: &str) -> Result<std::path::PathBuf, CommandError> {
    if rel.split('/').any(|c| c == "..") || rel.starts_with('/') {
        return Err(CommandError::PathEscapes(rel.into()));
    }
    Ok(root.join(rel))
}

pub struct CommandContext {
    pub workspaces_root: std::path::PathBuf,
    /// Repository / bundled-resources root where compose files live.
    pub resources_root: std::path::PathBuf,
    /// When true, render the preview and return without executing.
    pub dry_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandOutcome {
    /// What was (or would be) executed, human-readable.
    pub preview: String,
    /// None on dry-run.
    pub transcript: Option<CommandTranscript>,
}

impl StudioCommand {
    /// Build the concrete spec. Pure: no side effects, usable for previews.
    pub fn to_spec(&self, ctx: &CommandContext) -> Result<CommandSpec, CommandError> {
        let need = |name: &str| {
            binary_allowlist(name).ok_or_else(|| CommandError::BinaryUnavailable(name.into()))
        };
        Ok(match self {
            Self::ProbeVersion {
                binary,
                version_flag,
            } => CommandSpec::new(need(binary)?, &[version_flag.as_str()]),
            Self::DockerInfo => {
                CommandSpec::new(need("docker")?, &["info", "--format", "{{json .}}"])
            }
            Self::DockerComposeVersion => {
                CommandSpec::new(need("docker")?, &["compose", "version", "--short"])
            }
            Self::DockerRunHelloWorld => {
                let mut s = CommandSpec::new(
                    need("docker")?,
                    &[
                        "run",
                        "--rm",
                        "--name",
                        "studio-verify-hello",
                        "hello-world",
                    ],
                );
                s.timeout_secs = 120;
                s
            }
            Self::DockerCleanupVerification => {
                CommandSpec::new(need("docker")?, &["image", "rm", "-f", "hello-world"])
            }
            Self::OpenOfficialUrl { url } => {
                if !OFFICIAL_URLS.contains(&url.as_str()) {
                    return Err(CommandError::UrlNotAllowed(url.clone()));
                }
                CommandSpec::new(need("open")?, &[url.as_str()])
            }
            Self::OllamaListModels => CommandSpec::new(need("ollama")?, &["list"]),
            Self::GitCloneWorkspace { repo_url, dest_rel } => {
                if !repo_url.starts_with("https://") {
                    return Err(CommandError::GitUrlNotHttps(repo_url.clone()));
                }
                let dest = safe_join(&ctx.workspaces_root, dest_rel)?;
                let mut s =
                    CommandSpec::new(need("git")?, &["clone", "--depth", "1", repo_url.as_str()]);
                s.args.push(dest.to_string_lossy().into_owned());
                s.timeout_secs = 300;
                s
            }
            Self::UvCreateEnv {
                workspace_rel,
                python,
            } => {
                let ws = safe_join(&ctx.workspaces_root, workspace_rel)?;
                let mut s = CommandSpec::new(need("uv")?, &["venv", "--python", python.as_str()]);
                s.cwd = Some(ws.to_string_lossy().into_owned());
                s.timeout_secs = 300;
                s
            }
            Self::UvRunScript {
                workspace_rel,
                script_rel,
                args,
                timeout_secs,
            } => {
                let ws = safe_join(&ctx.workspaces_root, workspace_rel)?;
                // The script must live inside the workspace too.
                let _ = safe_join(&ws, script_rel)?;
                let mut s = CommandSpec::new(need("uv")?, &["run", script_rel.as_str()]);
                for a in args {
                    s.args.push(a.clone());
                }
                s.cwd = Some(ws.to_string_lossy().into_owned());
                s.timeout_secs = (*timeout_secs).clamp(1, 3600);
                s
            }
            Self::ComposeUp { stack_id, env } => {
                let file = ctx.resources_root.join(stack_file(stack_id)?);
                let mut s = CommandSpec::new(need("docker")?, &["compose", "-f"]);
                s.args.push(file.to_string_lossy().into_owned());
                for a in ["up", "-d", "--wait"] {
                    s.args.push(a.into());
                }
                s.env = env.clone();
                s.timeout_secs = 600;
                s
            }
            Self::ComposeDown {
                stack_id,
                env,
                remove_volumes,
            } => {
                let file = ctx.resources_root.join(stack_file(stack_id)?);
                let mut s = CommandSpec::new(need("docker")?, &["compose", "-f"]);
                s.args.push(file.to_string_lossy().into_owned());
                s.args.push("down".into());
                if *remove_volumes {
                    s.args.push("-v".into());
                }
                s.env = env.clone();
                s.timeout_secs = 300;
                s
            }
            Self::ComposePs { stack_id, env } => {
                let file = ctx.resources_root.join(stack_file(stack_id)?);
                let mut s = CommandSpec::new(need("docker")?, &["compose", "-f"]);
                s.args.push(file.to_string_lossy().into_owned());
                for a in ["ps", "--format", "json"] {
                    s.args.push(a.into());
                }
                s.env = env.clone();
                s.timeout_secs = 60;
                s
            }
            Self::ComposeLogs {
                stack_id,
                env,
                service,
                tail,
            } => {
                let file = ctx.resources_root.join(stack_file(stack_id)?);
                // Compose validates service names against the file; still
                // refuse anything shell-ish outright.
                if !service
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    return Err(CommandError::StackNotAllowed(format!(
                        "bad service name {service:?}"
                    )));
                }
                let mut s = CommandSpec::new(need("docker")?, &["compose", "-f"]);
                s.args.push(file.to_string_lossy().into_owned());
                for a in ["logs", "--no-color", "--tail"] {
                    s.args.push(a.into());
                }
                s.args.push((*tail).min(2000).to_string());
                s.args.push(service.clone());
                s.env = env.clone();
                s.timeout_secs = 60;
                s
            }
        })
    }

    pub fn execute(&self, ctx: &CommandContext) -> Result<CommandOutcome, CommandError> {
        let spec = self.to_spec(ctx)?;
        let preview = spec.preview();
        if ctx.dry_run {
            return Ok(CommandOutcome {
                preview,
                transcript: None,
            });
        }
        let transcript = run(&spec)?;
        Ok(CommandOutcome {
            preview,
            transcript: Some(transcript),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> CommandContext {
        CommandContext {
            workspaces_root: std::path::PathBuf::from("/tmp/studio-test-ws"),
            resources_root: std::path::PathBuf::from("/tmp/studio-test-res"),
            dry_run: true,
        }
    }

    #[test]
    fn preview_is_always_available_before_execution() {
        let cmd = StudioCommand::ProbeVersion {
            binary: "git".into(),
            version_flag: "--version".into(),
        };
        let out = cmd.execute(&ctx()).unwrap();
        assert!(out.preview.contains("git"));
        assert!(out.transcript.is_none(), "dry-run must not execute");
    }

    #[test]
    fn unofficial_url_is_refused() {
        let cmd = StudioCommand::OpenOfficialUrl {
            url: "https://evil.example.com/installer.dmg".into(),
        };
        assert!(matches!(
            cmd.to_spec(&ctx()),
            Err(CommandError::UrlNotAllowed(_))
        ));
    }

    #[test]
    fn path_traversal_is_refused() {
        let cmd = StudioCommand::UvCreateEnv {
            workspace_rel: "../../etc".into(),
            python: "3.12".into(),
        };
        assert!(matches!(
            cmd.to_spec(&ctx()),
            Err(CommandError::PathEscapes(_))
        ));
        let cmd = StudioCommand::UvRunScript {
            workspace_rel: "ok".into(),
            script_rel: "/etc/passwd".into(),
            args: vec![],
            timeout_secs: 5,
        };
        assert!(matches!(
            cmd.to_spec(&ctx()),
            Err(CommandError::PathEscapes(_))
        ));
    }

    #[test]
    fn non_https_git_url_is_refused() {
        let cmd = StudioCommand::GitCloneWorkspace {
            repo_url: "git@github.com:x/y.git".into(),
            dest_rel: "y".into(),
        };
        assert!(matches!(
            cmd.to_spec(&ctx()),
            Err(CommandError::GitUrlNotHttps(_))
        ));
    }

    #[test]
    fn unknown_binary_cannot_execute() {
        let cmd = StudioCommand::ProbeVersion {
            binary: "netcat".into(),
            version_flag: "-h".into(),
        };
        assert!(matches!(
            cmd.to_spec(&ctx()),
            Err(CommandError::BinaryUnavailable(_))
        ));
    }
}
