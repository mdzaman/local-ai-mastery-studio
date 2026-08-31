/**
 * Mechanical enforcement of ADR 0002: no arbitrary shell execution anywhere.
 *
 * Process creation is allowed in exactly two places: the platform process
 * primitive and (for daemon supervision only) the desktop shell. Everything
 * else must go through the typed command registry. A violation fails CI.
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

function rustFiles(dir) {
  const out = [];
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (e.name === 'target' || e.name.startsWith('.')) continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) out.push(...rustFiles(p));
    else if (e.name.endsWith('.rs')) out.push(p);
  }
  return out;
}

const ALLOWED_COMMAND_NEW = new Set([
  'crates/studio-platform/src/process.rs', // the one process primitive
  'apps/desktop/src-tauri/src/main.rs',    // daemon supervision only
  'apps/daemon/src/tools_api.rs',          // JupyterLab supervision (constant argv, allowlisted uv binary)
]);

// ADR 0011: the terminal module may use the PTY API, but must only ever spawn
// the user's own login shell and must not accept a program from the client.
const TERMINAL_FILE = 'apps/daemon/src/terminal.rs';

test('Command::new appears only in the process primitive and the shell supervisor', () => {
  const violations = [];
  for (const f of [...rustFiles(path.join(REPO, 'crates')), ...rustFiles(path.join(REPO, 'apps'))]) {
    const rel = path.relative(REPO, f);
    const src = fs.readFileSync(f, 'utf8');
    if (/Command::new|process::Command/.test(src) && !ALLOWED_COMMAND_NEW.has(rel)) {
      violations.push(rel);
    }
  }
  assert.deepEqual(violations, [], `process creation outside the allowlisted seam:\n${violations.join('\n')}`);
});

test('terminal module spawns only the user login shell (ADR 0011)', () => {
  const src = fs.readFileSync(path.join(REPO, TERMINAL_FILE), 'utf8');
  assert.ok(src.includes('std::env::var("SHELL")'), 'must resolve the user\'s own shell');
  assert.ok(src.includes('CommandBuilder::new(&shell)'), 'must spawn exactly that shell');
  // The WS protocol must not let the client name a program or command.
  for (const bad of ['"program"', '"command"', 'v["cmd"]', 'CommandBuilder::new(&msg', 'CommandBuilder::new(&data']) {
    assert.ok(!src.includes(bad), `terminal protocol must not carry ${bad}`);
  }
});

test('jupyter supervision uses only the allowlisted uv binary with constant argv', () => {
  const src = fs.readFileSync(path.join(REPO, 'apps/daemon/src/tools_api.rs'), 'utf8');
  assert.ok(src.includes('binary_allowlist("uv")'), 'jupyter must resolve uv through the allowlist');
  const flat = src.replace(/\s+/g, ' ');
  assert.ok(flat.includes('"run", "--with", "jupyterlab", "jupyter-lab"'), 'argv must be the jupyter constant');
});

test('no shell interpolation anywhere in Rust sources', () => {
  const violations = [];
  for (const f of [...rustFiles(path.join(REPO, 'crates')), ...rustFiles(path.join(REPO, 'apps'))]) {
    // The terminal module's /bin/zsh fallback is the ADR 0011 exception,
    // asserted by its own dedicated test above.
    if (path.relative(REPO, f) === TERMINAL_FILE) continue;
    const src = fs.readFileSync(f, 'utf8');
    for (const pat of ['"sh"', '"/bin/sh"', '"bash"', '"/bin/bash"', '"zsh"', '"-c"']) {
      // "-c" alone is fine as e.g. a python arg; flag only shell binaries + -c pairs.
      if (pat !== '"-c"' && src.includes(pat)) {
        violations.push(`${path.relative(REPO, f)}: ${pat}`);
      }
    }
    if (/(\/bin\/(sh|bash|zsh)|Command::new\(\s*"(sh|bash|zsh)"\s*\))/.test(src)) {
      violations.push(`${path.relative(REPO, f)}: shell binary reference`);
    }
  }
  assert.deepEqual(violations, [], violations.join('\n'));
});

test('daemon exposes no endpoint that accepts a command string', () => {
  const src = fs.readFileSync(path.join(REPO, 'apps/daemon/src/labs_api.rs'), 'utf8')
    + fs.readFileSync(path.join(REPO, 'apps/daemon/src/main.rs'), 'utf8')
    + fs.readFileSync(path.join(REPO, 'apps/daemon/src/ask.rs'), 'utf8');
  // Field-syntax patterns only: prose mentioning "shell" is documentation,
  // a deserialized field named shell/argv/command is the vulnerability.
  for (const field of [/\bcommand_string\s*:/, /\bshell\s*:\s*String/, /\bargv\s*:/, /\braw_command\s*:/, /std::process::exec/]) {
    assert.ok(!field.test(src), `daemon surface must not accept ${field}`);
  }
});

test('lab recipes never contain shell strings, only typed handlers', () => {
  const dir = path.join(REPO, 'labs/recipes');
  const handlers = new Set(['workspace_exec', 'guided_verify', 'author_artifact', 'acknowledge_reading', 'collect_external_evidence']);
  for (const track of fs.readdirSync(dir).filter((d) => fs.statSync(path.join(dir, d)).isDirectory())) {
    for (const f of fs.readdirSync(path.join(dir, track))) {
      const r = JSON.parse(fs.readFileSync(path.join(dir, track, f), 'utf8'));
      for (const a of r.actions) {
        assert.ok(handlers.has(a.handler), `${r.labId}/${a.actionId}: unknown handler ${a.handler}`);
        assert.ok(!('command' in a.args) && !('shell' in a.args), `${r.labId}/${a.actionId}: recipes must not carry command strings`);
      }
    }
  }
});

test('services in compose stacks bind loopback only', () => {
  for (const f of ['compose/core-services.yml', 'compose/observability.yml']) {
    const src = fs.readFileSync(path.join(REPO, f), 'utf8');
    for (const line of src.split('\n')) {
      const m = line.match(/^\s*-\s*"([^"]+):\d+"\s*$/);
      if (m) {
        assert.ok(m[1].startsWith('127.0.0.1:'), `${f}: non-loopback binding ${line.trim()}`);
      }
    }
  }
});
