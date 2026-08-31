//! Desktop shell for Local AI Mastery Studio.
//!
//! The shell owns exactly two jobs: run the daemon as a supervised child, and
//! present its loopback UI in a native window. All privileged behaviour lives
//! behind the daemon's typed command boundary (ADR 0001/0002); the shell adds
//! no IPC surface of its own.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

struct DaemonHandle(Mutex<Option<Child>>);

fn daemon_path() -> std::path::PathBuf {
    // Bundled layout: aimasteryd sits beside the app binary. Dev layout: the
    // workspace target directory.
    let exe = std::env::current_exe().expect("current_exe");
    let beside = exe.parent().unwrap().join("aimasteryd");
    if beside.exists() {
        return beside;
    }
    // Bundled layout: Contents/Resources/bin/aimasteryd.
    if let Some(bundled) = exe
        .parent()
        .and_then(|p| p.parent())
        .map(|contents| contents.join("Resources/bin/aimasteryd"))
        .filter(|p| p.exists())
    {
        return bundled;
    }
    exe.parent()
        .unwrap()
        .join("../../../target/debug/aimasteryd")
        .canonicalize()
        .unwrap_or(beside)
}

/// Spawn the daemon and wait for its "ready" line to learn the resolved port.
fn spawn_daemon() -> anyhow::Result<(Child, String)> {
    let mut child = Command::new(daemon_path())
        .env("STUDIO_SUPERVISED", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdout = child.stdout.take().expect("piped stdout");
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || std::time::Instant::now() > deadline {
            anyhow::bail!("daemon did not report ready");
        }
        if let Some(url) = line.strip_prefix("aimasteryd ready: ") {
            return Ok((child, url.trim().to_string()));
        }
    }
}

fn main() {
    let (child, url) = match spawn_daemon() {
        Ok(ok) => ok,
        Err(e) => {
            eprintln!("failed to start aimasteryd: {e}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .manage(DaemonHandle(Mutex::new(Some(child))))
        .setup(move |app| {
            let window = WebviewWindowBuilder::new(
                app,
                "main",
                WebviewUrl::External(url.parse().expect("daemon url")),
            )
            .title("Local AI Mastery Studio")
            .inner_size(1440.0, 920.0)
            .min_inner_size(1024.0, 700.0)
            .visible(true)
            .focused(true)
            .center()
            .build()?;
            // Belt and braces: some launch paths (LaunchServices, spaces) can
            // leave a new window unfocused or off the active display.
            window.show()?;
            window.set_focus()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                if let Some(handle) = window.app_handle().try_state::<DaemonHandle>() {
                    if let Some(mut child) = handle.0.lock().unwrap().take() {
                        let _ = child.kill();
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Local AI Mastery Studio");
}
