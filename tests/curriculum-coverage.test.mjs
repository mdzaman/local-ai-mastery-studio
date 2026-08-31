/**
 * The no-gap curriculum gate.
 *
 * These tests deliberately re-derive every count straight from the canonical
 * HTML rather than trusting the generated manifest, so a bug in the importer
 * cannot make the coverage report agree with itself.
 *
 *   node --test tests/
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { readSource, toText, sha256 } from '../packages/curriculum-importer/src/html-source.mjs';
import { ACTION_TYPES } from '../packages/curriculum-importer/src/action-types.mjs';
import { TRACKS, CAPSTONE_DAYS } from '../packages/curriculum-importer/src/build-manifest.mjs';
import { runImport } from '../packages/curriculum-importer/src/import.mjs';
import { findGaps } from '../packages/curriculum-importer/src/traceability.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SRC_DIR = path.join(REPO, 'curriculum/sources');

const imported = runImport();

/** Independent, importer-free reading of the raw HTML. */
const raw = TRACKS.map((t) => ({ trackId: t.trackId, file: t.file, ...readSource(path.join(SRC_DIR, t.file)) }));

test('vendored sources match the committed SHA256SUMS', () => {
  const sums = fs.readFileSync(path.join(SRC_DIR, 'SHA256SUMS'), 'utf8')
    .trim().split('\n').map((l) => l.trim().split(/\s+/));
  assert.equal(sums.length, 2, 'expected two vendored curriculum sources');
  for (const [want, file] of sums) {
    const got = sha256(fs.readFileSync(path.join(SRC_DIR, file)));
    assert.equal(got, want, `${file} content does not match its recorded hash`);
  }
});

test('both tracks import with 90 contiguous days and 6 phases', () => {
  assert.equal(raw.length, 2);
  for (const r of raw) {
    assert.equal(r.curriculum.length, 90, `${r.trackId} must have 90 days`);
    const days = r.curriculum.map((d) => d.day);
    assert.deepEqual(days, Array.from({ length: 90 }, (_, i) => i + 1), `${r.trackId} day numbering must be 1..90 contiguous`);
    assert.deepEqual(Object.keys(r.phases).map(Number).sort((a, b) => a - b), [1, 2, 3, 4, 5, 6]);
    for (const d of r.curriculum) assert.ok(d.phase >= 1 && d.phase <= 6, `${r.trackId} d${d.day} phase out of range`);
  }
});

test('manifest totals equal an independent recount of the HTML', () => {
  const independent = { days: 0, objectives: 0, vocabulary: 0, steps: 0, watchResources: 0, readResources: 0, builds: 0, conceptMaps: 0 };
  for (const r of raw) {
    for (const d of r.curriculum) {
      independent.days += 1;
      independent.objectives += d.obj.length;
      independent.vocabulary += d.vocab.length;
      independent.steps += d.steps.length;
      independent.watchResources += d.watch.length;
      independent.readResources += d.read.length;
      if (d.build) independent.builds += 1;
      if (d.visual) independent.conceptMaps += 1;
    }
  }
  const t = imported.totals;
  for (const k of Object.keys(independent)) {
    assert.equal(t[k], independent[k], `total ${k}: manifest says ${t[k]}, source says ${independent[k]}`);
  }
});

test('the release-gate headline counts are exactly as specified', () => {
  const t = imported.totals;
  assert.equal(t.tracks, 2);
  assert.equal(t.days, 180, 'the product must cover all 180 curriculum days');
  assert.equal(t.steps, 900);
  assert.equal(t.objectives, 900);
  assert.equal(t.builds, 180);
  assert.equal(t.capstones, CAPSTONE_DAYS.length * 2);
});

test('every source step is classified — no unclassified steps survive', () => {
  const bad = [];
  for (const tr of imported.manifest.tracks) for (const d of tr.days) for (const s of d.steps) {
    if (!ACTION_TYPES.includes(s.actionType)) bad.push(`${s.stepId} -> ${s.actionType}`);
  }
  assert.deepEqual(bad, [], `unclassified steps must be curated in step-overrides.json:\n${bad.join('\n')}`);
});

test('every raw source step appears exactly once in the traceability matrix', () => {
  const rawSteps = [];
  for (const r of raw) for (const d of r.curriculum) for (const s of d.steps) rawSteps.push(toText(s));
  const traced = imported.rows.filter((x) => x.unitKind === 'step').map((x) => x.sourceText);
  assert.equal(traced.length, rawSteps.length, 'step row count must equal raw step count');

  const count = (arr) => arr.reduce((m, v) => m.set(v, (m.get(v) || 0) + 1), new Map());
  const a = count(rawSteps); const b = count(traced);
  const missing = [...a].filter(([k, v]) => b.get(k) !== v).map(([k]) => k);
  assert.deepEqual(missing, [], 'every source step must be traced verbatim, none dropped or merged');
});

test('no gaps: every traceability row has a recipe, validator, evidence rule and fidelity mode', () => {
  const gaps = findGaps(imported.rows);
  assert.deepEqual(gaps, [], `coverage gaps found:\n${gaps.slice(0, 25).map((g) => `${g.unitId}: missing ${g.missing.join(', ')}`).join('\n')}`);
});

test('traceability unit IDs are unique', () => {
  const seen = new Set(); const dupes = [];
  for (const r of imported.rows) { if (seen.has(r.unitId)) dupes.push(r.unitId); seen.add(r.unitId); }
  assert.deepEqual(dupes, [], 'duplicate unit IDs would let one row mask another');
});

test('every day carries a build task, notes field and progress record', () => {
  for (const tr of imported.manifest.tracks) for (const d of tr.days) {
    assert.ok(d.build && d.build.text.length > 0, `${d.dayId} missing build task`);
    assert.ok(d.notes.persisted, `${d.dayId} missing notes field`);
    assert.ok(d.progress.states.includes('mastered'), `${d.dayId} missing mastered progress state`);
  }
});

test('every external resource has an absolute http(s) URL', () => {
  const bad = [];
  for (const tr of imported.manifest.tracks) for (const d of tr.days) for (const r of [...d.watch, ...d.read]) {
    if (!r.url || !/^https?:\/\//.test(r.url)) bad.push(`${r.resourceId} -> ${r.url}`);
  }
  assert.deepEqual(bad, [], `resources must link to a real primary source:\n${bad.join('\n')}`);
});

test('both career pathways and both skills matrices are imported', () => {
  assert.equal(imported.totals.pathways, 2);
  assert.equal(imported.totals.matrices, 2);
  assert.ok(imported.totals.pathwayStages > 0);
  assert.ok(imported.totals.matrixEntries > 0);
  for (const tr of imported.manifest.tracks) {
    assert.ok(tr.outcomes.pathway.stages.length > 0, `${tr.trackId} pathway empty`);
    assert.ok(tr.outcomes.matrix.entries.length > 0, `${tr.trackId} matrix empty`);
  }
});

test('no stale step overrides — every override targets a real step', () => {
  const ov = JSON.parse(fs.readFileSync(path.join(REPO, 'curriculum/traceability/step-overrides.json'), 'utf8')).overrides;
  const ids = new Set();
  for (const tr of imported.manifest.tracks) for (const d of tr.days) for (const s of d.steps) ids.add(s.stepId);
  const stale = Object.keys(ov).filter((k) => !ids.has(k));
  assert.deepEqual(stale, [], 'stale overrides mask real classification failures');
});

test('concept-map coverage is recorded honestly per track', () => {
  const byTrack = Object.fromEntries(imported.manifest.tracks.map((t) => [t.trackId, t.days.filter((d) => d.conceptMap.present).length]));
  // The GenAI track ships a concept map on every day; the AI Architecture
  // source contains none. This asymmetry is recorded, never papered over.
  assert.equal(byTrack['genai-systems-engineering'], 90);
  assert.equal(byTrack['ai-architecture'], 0);
  const absent = imported.rows.filter((r) => r.unitKind === 'concept_map' && r.implementationStatus === 'not_applicable_source_absent');
  assert.equal(absent.length, 90, 'days without a source concept map must be explicitly marked, not silently skipped');
});
