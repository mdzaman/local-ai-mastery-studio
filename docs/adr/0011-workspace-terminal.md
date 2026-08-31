# ADR 0011 — The workspace terminal is the user's own shell, not an API

- Status: Accepted
- Date: 2026-08-30

## Context
Labs need an interactive terminal (xterm.js) in the workspace. ADR 0002 forbids
executing command strings received from the frontend — and a naive terminal
endpoint ("POST /exec {cmd}") would be exactly that.

## Decision
The terminal endpoint spawns exactly one thing: the **user's default login
shell** (`$SHELL`, fallback `/bin/zsh`) in the lab's workspace directory, on a
PTY. The WebSocket protocol carries only keystrokes and resize events — there
is no field anywhere in the API through which a program name or command string
can be supplied. This makes the feature equivalent to the user opening
Terminal.app and `cd`-ing into the workspace: the human types; Studio only
relays.

Ask Studio, lab recipes and every automated path remain barred from the
terminal: nothing in the codebase writes to a terminal session except the
WebSocket handler relaying the user's own bytes, and terminals are only
created by an explicit user gesture in the UI.

## Enforcement
- `apps/daemon/src/terminal.rs` is the only file allowed to use the PTY API,
  and the security lint asserts its spawn call references `$SHELL` and takes
  no client-supplied program.
- Terminal sessions are logged to the audit table (opened/closed, workspace,
  duration — never keystrokes).

## Consequences
- Learners get a real shell where the curriculum expects one.
- The "no arbitrary shell *from the API*" invariant survives: the API can
  still only relay input to a shell the user already owns.
