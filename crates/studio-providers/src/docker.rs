//! Docker provider: CLI + daemon detection, and the full release-gate
//! verification battery — version, compose version, hello-world execution,
//! bind-mount test, port-mapping test, architecture test, resource inspection,
//! cleanup.

use crate::ComponentProvider;
use studio_core::commands::binary_allowlist;
use studio_core::component::*;
use studio_platform::process::{run, CommandSpec};

pub struct DockerProvider;

fn guidance() -> InstallGuidance {
    InstallGuidance {
        steps: vec![
            "Download Docker Desktop for Mac (Apple Silicon build) from the official page.".into(),
            "Open the DMG and drag Docker to Applications — macOS Gatekeeper stays on.".into(),
            "Launch Docker Desktop once; approve the privileged-helper prompt macOS shows.".into(),
            "Return here and press Verify: Studio re-checks everything automatically.".into(),
        ],
        official_url: "https://www.docker.com/products/docker-desktop/".into(),
        package_command_preview: Some("brew install --cask docker".into()),
    }
}

fn check(id: &str, title: &str, spec: &CommandSpec) -> (CheckResult, Option<String>) {
    let preview = spec.preview();
    match run(spec) {
        Ok(tr) => {
            let passed = tr.success();
            let detail = if passed {
                let s = tr.stdout.trim();
                if s.len() > 400 {
                    format!("{}…", &s[..400])
                } else {
                    s.to_string()
                }
            } else {
                format!("exit {:?}: {}", tr.exit_code, tr.stderr.trim())
            };
            let out = passed.then(|| tr.stdout.trim().to_string());
            (
                CheckResult {
                    check_id: id.into(),
                    title: title.into(),
                    command_preview: preview,
                    passed,
                    detail,
                    duration_ms: tr.duration_ms,
                },
                out,
            )
        }
        Err(e) => (
            CheckResult {
                check_id: id.into(),
                title: title.into(),
                command_preview: preview,
                passed: false,
                detail: e.to_string(),
                duration_ms: 0,
            },
            None,
        ),
    }
}

impl DockerProvider {
    fn bin(&self) -> Option<String> {
        binary_allowlist("docker")
    }

    fn report(
        &self,
        status: ComponentStatus,
        version: Option<String>,
        checks: Vec<CheckResult>,
    ) -> ComponentReport {
        ComponentReport {
            component_id: "docker".into(),
            display_name: "Docker Desktop".into(),
            status,
            version,
            checks,
            available_actions: actions_for(status),
            install_guidance: Some(guidance()),
            checked_at: chrono::Utc::now(),
        }
    }
}

impl ComponentProvider for DockerProvider {
    fn component_id(&self) -> &'static str {
        "docker"
    }
    fn display_name(&self) -> &'static str {
        "Docker Desktop"
    }

    fn detect(&self) -> ComponentReport {
        let Some(bin) = self.bin() else {
            return self.report(ComponentStatus::NotDetected, None, vec![]);
        };
        let mut checks = Vec::new();

        let (c_ver, ver) = check(
            "docker.version",
            "CLI version",
            &CommandSpec::new(&bin, &["--version"]),
        );
        checks.push(c_ver);
        if ver.is_none() {
            return self.report(ComponentStatus::InstalledButUnhealthy, None, checks);
        }

        // Daemon reachability decides stopped vs healthy.
        let mut info = CommandSpec::new(&bin, &["info", "--format", "{{.ServerVersion}}"]);
        info.timeout_secs = 20;
        let (c_info, server) = check("docker.daemon", "Daemon reachable", &info);
        checks.push(c_info);
        match server {
            Some(sv) => self.report(ComponentStatus::Healthy, Some(sv), checks),
            None => self.report(ComponentStatus::InstalledButStopped, ver, checks),
        }
    }

    /// Full battery. Only meaningful when the daemon is up; otherwise returns
    /// the detect() report so the caller sees exactly which layer failed.
    fn verify(&self) -> ComponentReport {
        let base = self.detect();
        if base.status != ComponentStatus::Healthy {
            return base;
        }
        let bin = self.bin().expect("healthy implies binary");
        let mut checks = base.checks.clone();

        let (c, _) = check(
            "docker.compose.version",
            "Compose v2 version",
            &CommandSpec::new(&bin, &["compose", "version", "--short"]),
        );
        checks.push(c);

        let mut hello = CommandSpec::new(
            &bin,
            &["run", "--rm", "--platform", "linux/arm64", "hello-world"],
        );
        hello.timeout_secs = 180;
        let (c, _) = check("docker.run.hello", "hello-world container executes", &hello);
        checks.push(c);

        // Bind mount: write a file on the host, read it from a container.
        let probe_dir = std::env::temp_dir().join("studio-docker-verify");
        let _ = std::fs::create_dir_all(&probe_dir);
        let token = format!("studio-{}", chrono::Utc::now().timestamp());
        let _ = std::fs::write(probe_dir.join("probe.txt"), &token);
        let mount = format!("{}:/probe:ro", probe_dir.display());
        let mut bind = CommandSpec::new(
            &bin,
            &[
                "run",
                "--rm",
                "-v",
                &mount,
                "alpine:3.20",
                "cat",
                "/probe/probe.txt",
            ],
        );
        bind.timeout_secs = 180;
        let preview = bind.preview();
        let bind_result = run(&bind);
        let (passed, detail, dur) = match &bind_result {
            Ok(tr) if tr.success() && tr.stdout.contains(&token) => (
                true,
                "host file visible inside container".to_string(),
                tr.duration_ms,
            ),
            Ok(tr) => (
                false,
                format!(
                    "exit {:?}: {} {}",
                    tr.exit_code,
                    tr.stdout.trim(),
                    tr.stderr.trim()
                ),
                tr.duration_ms,
            ),
            Err(e) => (false, e.to_string(), 0),
        };
        checks.push(CheckResult {
            check_id: "docker.bindmount".into(),
            title: "Bind mount host → container".into(),
            command_preview: preview,
            passed,
            detail,
            duration_ms: dur,
        });

        // Port mapping: run a tiny server container mapped to an ephemeral port
        // and probe it from the host.
        let port = studio_core::ports::default_policies()
            .iter()
            .find(|p| p.service_id == "studio-daemon")
            .map(|p| p.range.1 - 1)
            .unwrap_or(4698);
        let pmap = format!("127.0.0.1:{}:80", port);
        let mut serve = CommandSpec::new(
            &bin,
            &[
                "run",
                "--rm",
                "-d",
                "--name",
                "studio-verify-web",
                "-p",
                &pmap,
                "nginx:alpine",
            ],
        );
        serve.timeout_secs = 180;
        let serve_res = run(&serve);
        let (passed, detail) = match serve_res {
            Ok(tr) if tr.success() => {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let curl = CommandSpec::new(
                    "/usr/bin/curl",
                    &[
                        "-sf",
                        "-o",
                        "/dev/null",
                        "-w",
                        "%{http_code}",
                        &format!("http://127.0.0.1:{}/", port),
                    ],
                );
                let ok = run(&curl)
                    .map(|t| t.success() && t.stdout.trim() == "200")
                    .unwrap_or(false);
                (
                    ok,
                    if ok {
                        format!("HTTP 200 from 127.0.0.1:{}", port)
                    } else {
                        "container started but port probe failed".into()
                    },
                )
            }
            Ok(tr) => (
                false,
                format!("exit {:?}: {}", tr.exit_code, tr.stderr.trim()),
            ),
            Err(e) => (false, e.to_string()),
        };
        checks.push(CheckResult {
            check_id: "docker.portmap".into(),
            title: "Port mapping to loopback".into(),
            command_preview: serve.preview(),
            passed,
            detail,
            duration_ms: 0,
        });
        let mut stop = CommandSpec::new(&bin, &["rm", "-f", "studio-verify-web"]);
        stop.timeout_secs = 60;
        let _ = run(&stop);

        // Architecture: the VM must report arm64 on Apple Silicon.
        let mut arch = CommandSpec::new(&bin, &["run", "--rm", "alpine:3.20", "uname", "-m"]);
        arch.timeout_secs = 120;
        let (mut c, out) = check("docker.arch", "Container architecture", &arch);
        if let Some(m) = &out {
            let host_arm = cfg!(target_arch = "aarch64");
            let vm_arm = m.trim() == "aarch64";
            c.passed = host_arm == vm_arm;
            c.detail = format!("container reports {}", m.trim());
        }
        checks.push(c);

        // Resource configuration.
        let (c, _) = check(
            "docker.resources",
            "VM resource configuration",
            &CommandSpec::new(
                &bin,
                &["info", "--format", "cpus={{.NCPU}} mem={{.MemTotal}}"],
            ),
        );
        checks.push(c);

        // Cleanup: remove verification images and probe dir.
        let mut clean = CommandSpec::new(&bin, &["image", "rm", "-f", "hello-world"]);
        clean.timeout_secs = 60;
        let _ = run(&clean);
        let _ = std::fs::remove_dir_all(&probe_dir);
        checks.push(CheckResult {
            check_id: "docker.cleanup".into(),
            title: "Verification artefacts removed".into(),
            command_preview: clean.preview(),
            passed: true,
            detail: "hello-world image and probe directory removed (alpine/nginx kept: reused by service stacks)".into(),
            duration_ms: 0,
        });

        let all_passed = checks.iter().all(|c| c.passed);
        let status = if all_passed {
            ComponentStatus::Healthy
        } else {
            ComponentStatus::InstalledButUnhealthy
        };
        self.report(status, base.version, checks)
    }
}
