#!/usr/bin/env node
/**
 * Generates one declarative lab recipe per curriculum day (180 total) from the
 * verified manifest. Each recipe maps every source step one-to-one to a typed
 * action, carries validators and evidence rules per execution type, and is
 * sealed with an integrity hash that the Rust lab engine re-verifies.
 *
 * The integrity hash must byte-match studio-core's `integrity_hash`: JSON with
 * keys sorted recursively, `integrity` nulled, compact separators, SHA-256.
 */
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const manifest = JSON.parse(fs.readFileSync(path.join(REPO, 'curriculum/manifests/curriculum.manifest.json'), 'utf8'));
const OUT = path.join(REPO, 'labs/recipes');

/** Handler vocabulary — must stay in sync with the daemon's lab runner. */
const HANDLER_BY_TYPE = {
  automated: 'workspace_exec',
  guided_with_verification: 'guided_verify',
  interactive_workspace: 'author_artifact',
  reading_or_reference: 'acknowledge_reading',
  manual_external_with_evidence: 'collect_external_evidence',
};

const VALIDATOR_KIND = {
  automated: 'assertion',
  guided_with_verification: 'state_probe',
  interactive_workspace: 'artifact_presence_and_shape',
  reading_or_reference: 'acknowledgement',
  manual_external_with_evidence: 'evidence_presence',
};

const EVIDENCE = {
  automated: 'command_transcript_and_artifact',
  guided_with_verification: 'post_state_probe',
  interactive_workspace: 'authored_artifact',
  reading_or_reference: 'acknowledgement_with_source_ref',
  manual_external_with_evidence: 'user_supplied_url_or_upload',
};

/** Component requirements inferred from step text, conservative. */
function componentsFor(day) {
  const text = day.steps.map((s) => s.text).join(' ').toLowerCase() + ' ' + day.build.text.toLowerCase();
  const comps = new Set(['uv']); // every workspace gets a managed Python env
  if (/\bdocker|container|compose\b/.test(text)) comps.add('docker');
  if (/\bollama\b/.test(text)) comps.add('ollama');
  if (/\blm studio|lmstudio\b/.test(text)) comps.add('lmstudio');
  if (/\bgit\b|repo(sitory)?\b/.test(text)) comps.add('git');
  return [...comps];
}

function servicesFor(day) {
  const text = day.steps.map((s) => s.text).join(' ').toLowerCase();
  const svcs = [];
  if (/\bpostgres|pgvector\b/.test(text)) svcs.push('postgres');
  if (/\bredis\b/.test(text)) svcs.push('redis');
  if (/\bqdrant|vector (db|database|store)\b/.test(text)) svcs.push('qdrant');
  if (/\btemporal\b/.test(text)) svcs.push('temporal');
  if (/\blangfuse\b/.test(text)) svcs.push('langfuse');
  if (/\bphoenix\b/.test(text)) svcs.push('phoenix');
  if (/\botel|opentelemetry|collector\b/.test(text)) svcs.push('otel-collector');
  if (/\bminio|s3\b/.test(text)) svcs.push('minio');
  return svcs;
}

/** Rust-compatible canonical hash. */
function integrityHash(recipe) {
  const canon = (v) => {
    if (Array.isArray(v)) return v.map(canon);
    if (v && typeof v === 'object') {
      return Object.keys(v).sort().reduce((a, k) => { a[k] = canon(v[k]); return a; }, {});
    }
    return v;
  };
  const body = { ...recipe, integrity: null };
  return crypto.createHash('sha256').update(JSON.stringify(canon(body))).digest('hex');
}

fs.rmSync(OUT, { recursive: true, force: true });
fs.mkdirSync(OUT, { recursive: true });

let count = 0;
const index = [];
for (const track of manifest.tracks) {
  for (const day of track.days) {
    const actions = [];
    const sourceSteps = [];
    const validation = [];
    const evidence = new Set();

    for (const s of day.steps) {
      const actionId = `a${s.index}`;
      const handler = HANDLER_BY_TYPE[s.actionType];
      if (!handler) throw new Error(`no handler for ${s.actionType} at ${s.stepId}`);
      actions.push({
        actionId,
        handler,
        args: {
          stepId: s.stepId,
          instruction: s.text,
          ...(s.actionType === 'reading_or_reference'
            ? { resources: [...day.watch, ...day.read].map((r) => ({ label: r.label, url: r.url })) }
            : {}),
          ...(s.actionType === 'interactive_workspace'
            ? { artifactPath: `artifacts/step-${s.index}.md` }
            : {}),
          ...(s.actionType === 'automated'
            ? { scriptPath: `steps/step-${s.index}.py`, timeoutSecs: 900 }
            : {}),
        },
        mutates: s.actionType === 'automated' || s.actionType === 'guided_with_verification',
        requiresConfirmation: s.actionType === 'guided_with_verification',
      });
      sourceSteps.push({
        stepId: s.stepId,
        index: s.index,
        text: s.text,
        actionType: s.actionType,
        implements: [actionId],
      });
      validation.push({
        validatorId: `v-s${s.index}`,
        kind: VALIDATOR_KIND[s.actionType],
        spec: { stepId: s.stepId, actionId },
      });
      evidence.add(EVIDENCE[s.actionType]);
    }

    // The build task is a required artifact with its own validator.
    validation.push({
      validatorId: 'v-build-artifact',
      kind: 'artifact_presence_and_shape',
      spec: { buildId: day.build.buildId, description: day.build.text, artifactPath: 'artifacts/build/' },
    });
    evidence.add('authored_artifact');
    if (day.isCapstone) {
      validation.push({
        validatorId: 'v-capstone-e2e',
        kind: 'artifact_presence_and_shape',
        spec: { capstoneId: day.capstoneId, endToEnd: true, artifactPath: 'artifacts/capstone/' },
      });
    }

    const hasAutomated = day.steps.some((s) => s.actionType === 'automated');
    const recipe = {
      labId: day.dayId,
      schemaVersion: 1,
      trackId: track.trackId,
      day: day.day,
      phase: day.phase,
      title: day.title,
      sourceHash: day.sourceHash,
      sourceSteps,
      actions,
      fidelityModes: hasAutomated ? ['full', 'scaled', 'simulation'] : ['full'],
      validation,
      evidence: [...evidence],
      platforms: ['macos'],
      security: {
        classification: hasAutomated ? 'local_write' : 'read_only',
        notes: null,
      },
      requires: {
        components: componentsFor(day),
        models: [],
        services: servicesFor(day),
        network: 'download_only',
      },
      cleanup: [{ op: 'remove_workspace_caches' }],
      reset: [{ op: 'reset_workspace', keep: ['artifacts/'] }],
      integrity: null,
    };
    recipe.integrity = integrityHash(recipe);

    const dir = path.join(OUT, track.trackId);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, `d${String(day.day).padStart(3, '0')}.json`), JSON.stringify(recipe, null, 2) + '\n');
    index.push({ labId: recipe.labId, trackId: track.trackId, day: day.day, phase: day.phase, title: recipe.title, isCapstone: day.isCapstone, fidelityModes: recipe.fidelityModes, security: recipe.security.classification, requires: recipe.requires });
    count++;
  }
}
fs.writeFileSync(path.join(OUT, 'index.json'), JSON.stringify({ generated: count, recipes: index }, null, 2) + '\n');
console.log(`generated ${count} lab recipes into labs/recipes/`);
