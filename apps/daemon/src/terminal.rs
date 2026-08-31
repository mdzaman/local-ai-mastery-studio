//! Workspace terminal (ADR 0011).
//!
//! Spawns the user's own login shell on a PTY in a lab workspace and relays
//! bytes over a WebSocket. The client protocol carries keystrokes and resize
//! events only — no program names, no command strings. This module is the
//! single PTY user in the codebase and is allowlisted as such by the security
//! lint.

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxPath, State};
use axum::response::IntoResponse;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use serde_json::json;
use std::io::{Read, Write};

pub async fn terminal_ws(
    AxPath((track, day)): AxPath<(String, u8)>,
    State(app): State<super::Shared>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| session(socket, app, track, day))
}

async fn session(mut socket: WebSocket, app: super::Shared, track: String, day: u8) {
    let ws_dir = studio_platform::current_adapter()
        .paths()
        .workspaces_dir()
        .join(&track)
        .join(format!("d{day:03}"));
    if !ws_dir.exists() {
        let _ = socket
            .send(Message::Text(
                json!({"type": "error", "detail": "workspace not prepared yet — press Prepare workspace first"}).to_string(),
            ))
            .await;
        return;
    }

    // The ONLY thing this endpoint can start: the user's own login shell.
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let pty = match native_pty_system().openpty(PtySize {
        rows: 30,
        cols: 100,
        pixel_width: 0,
        pixel_height: 0,
    }) {
        Ok(p) => p,
        Err(e) => {
            let _ = socket
                .send(Message::Text(
                    json!({"type": "error", "detail": e.to_string()}).to_string(),
                ))
                .await;
            return;
        }
    };
    let mut cmd = CommandBuilder::new(&shell);
    cmd.arg("-l"); // login shell: the user's own environment, like Terminal.app
    cmd.cwd(&ws_dir);
    // Activate the workspace's uv environment on PATH for convenience.
    let venv_bin = ws_dir.join(".venv/bin");
    if venv_bin.exists() {
        let path = format!(
            "{}:{}",
            venv_bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        cmd.env("PATH", path);
        cmd.env("VIRTUAL_ENV", ws_dir.join(".venv"));
    }

    let mut child = match pty.slave.spawn_command(cmd) {
        Ok(c) => c,
        Err(e) => {
            let _ = socket
                .send(Message::Text(
                    json!({"type": "error", "detail": e.to_string()}).to_string(),
                ))
                .await;
            return;
        }
    };
    let started = std::time::Instant::now();
    let _ = app.store.audit(
        "user",
        "terminal_opened",
        &json!({"workspace": format!("{track}/d{day:03}"), "shell": shell}),
    );

    let mut reader = pty.master.try_clone_reader().expect("pty reader");
    let mut writer = pty.master.take_writer().expect("pty writer");

    // PTY -> WS pump on a blocking thread feeding a channel.
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(64);
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            if tx.blocking_send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });

    loop {
        tokio::select! {
            chunk = rx.recv() => match chunk {
                Some(bytes) => {
                    if socket.send(Message::Binary(bytes)).await.is_err() {
                        break;
                    }
                }
                None => break, // shell exited
            },
            msg = socket.recv() => match msg {
                Some(Ok(Message::Binary(data))) => {
                    // Keystrokes from the human, relayed verbatim.
                    if writer.write_all(&data).is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(t))) => {
                    // Control channel: resize only.
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                        if v["type"] == "resize" {
                            let rows = v["rows"].as_u64().unwrap_or(30) as u16;
                            let cols = v["cols"].as_u64().unwrap_or(100) as u16;
                            let _ = pty.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
                        }
                    }
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(_)) => {}
                Some(Err(_)) => break,
            },
        }
    }
    let _ = child.kill();
    let _ = app.store.audit(
        "user",
        "terminal_closed",
        &json!({"workspace": format!("{track}/d{day:03}"), "durationSecs": started.elapsed().as_secs()}),
    );
}
