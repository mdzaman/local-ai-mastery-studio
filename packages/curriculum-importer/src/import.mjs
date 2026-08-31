#!/usr/bin/env node
/**
 * Milestone 0 importer entrypoint.
 *
 *   node packages/curriculum-importer/src/import.mjs [--check]
 *
 * Writes the normalised curriculum manifest and the traceability matrix.
 * With --check it writes nothing and exits non-zero if the committed outputs
 * differ from a fresh import (used by CI to prove the manifest is in sync).
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { classifyStep } from './action-types.mjs';
import { TRACKS, buildTrack, countTotals } from './build-manifest.mjs';
import { buildTraceability, findGaps, TYPE_POLICY } from './traceability.mjs';
import { stableHash } from './html-source.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
export const REPO = path.resolve(HERE, '../../..');
const SRC_DIR = path.join(REPO, 'curriculum/sources');
const MANIFEST_DIR = path.join(REPO, 'curriculum/manifests');
const TRACE_DIR = path.join(REPO, 'curriculum/traceability');

export function runImport() {
  const overridesFile = JSON.parse(fs.readFileSync(path.join(TRACE_DIR, 'step-overrides.json'), 'utf8'));
  const overrides = overridesFile.overrides ?? {};

  const tracks = TRACKS.map((t) => buildTrack(t.trackId, path.join(SRC_DIR, t.file), classifyStep, overrides));
  const totals = countTotals(tracks);
  const rows = buildTraceability(tracks);
  const gaps = findGaps(rows);

  const byActionType = {};
  const byResolvedBy = {};
  for (const tr of tracks) for (const d of tr.days) for (const s of d.steps) {
    byActionType[s.actionType] = (byActionType[s.actionType] || 0) + 1;
    byResolvedBy[s.classifier.resolvedBy] = (byResolvedBy[s.classifier.resolvedBy] || 0) + 1;
  }
  const byUnitKind = {};
  for (const r of rows) byUnitKind[r.unitKind] = (byUnitKind[r.unitKind] || 0) + 1;

  const manifest = {
    manifestVersion: '1.0.0',
    product: 'Local AI Mastery Studio',
    generator: 'packages/curriculum-importer',
    sources: tracks.map((t) => ({ trackId: t.trackId, ...t.source })),
    totals,
    tracks,
  };
  manifest.manifestHash = stableHash({ sources: manifest.sources, totals, tracks });

  const coverage = {
    reportVersion: '1.0.0',
    manifestHash: manifest.manifestHash,
    sources: manifest.sources,
    totals,
    rowCount: rows.length,
    byUnitKind,
    stepsByActionType: byActionType,
    stepsByResolution: byResolvedBy,
    typePolicy: TYPE_POLICY,
    gapCount: gaps.length,
    gaps,
    rows,
  };

  return { manifest, coverage, gaps, totals, rows };
}

function writeJson(p, obj) {
  fs.mkdirSync(path.dirname(p), { recursive: true });
  fs.writeFileSync(p, JSON.stringify(obj, null, 2) + '\n');
}

function toCsv(rows) {
  const cols = ['trackId', 'day', 'phase', 'unitKind', 'unitId', 'unitIndex', 'actionType',
    'implementationRecipeId', 'validatorId', 'requiredEvidence', 'fidelityModes',
    'platformSupport', 'implementationStatus', 'automatedTestStatus', 'sourceText'];
  const esc = (v) => {
    const s = Array.isArray(v) ? v.join(' ') : v == null ? '' : String(v);
    return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s;
  };
  return [cols.join(','), ...rows.map((r) => cols.map((c) => esc(r[c])).join(','))].join('\n') + '\n';
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const check = process.argv.includes('--check');
  const { manifest, coverage, gaps, totals, rows } = runImport();

  const manifestPath = path.join(MANIFEST_DIR, 'curriculum.manifest.json');
  const coveragePath = path.join(TRACE_DIR, 'coverage-report.json');
  const csvPath = path.join(TRACE_DIR, 'coverage-matrix.csv');

  if (check) {
    let drift = false;
    for (const [p, want] of [[manifestPath, JSON.stringify(manifest, null, 2) + '\n'],
                             [coveragePath, JSON.stringify(coverage, null, 2) + '\n']]) {
      const have = fs.existsSync(p) ? fs.readFileSync(p, 'utf8') : null;
      if (have !== want) { console.error(`DRIFT: ${path.relative(REPO, p)} is not in sync with the source HTML`); drift = true; }
    }
    if (drift) process.exit(2);
    console.log('manifest and coverage report are in sync with source');
  } else {
    writeJson(manifestPath, manifest);
    writeJson(coveragePath, coverage);
    fs.writeFileSync(csvPath, toCsv(rows));
  }

  console.log('--- Local AI Mastery Studio :: curriculum import ---');
  for (const s of manifest.sources) console.log(`  source ${s.trackId.padEnd(26)} ${s.sha256.slice(0, 16)}  ${s.bytes} bytes`);
  console.log('  totals:', JSON.stringify(totals));
  console.log('  traceability rows:', rows.length);
  console.log('  steps by action type:', JSON.stringify(coverage.stepsByActionType));
  console.log('  step resolution:', JSON.stringify(coverage.stepsByResolution));
  console.log(gaps.length === 0 ? '  GAPS: 0 — no-gap coverage satisfied' : `  GAPS: ${gaps.length}`);
  if (gaps.length) { for (const g of gaps.slice(0, 20)) console.error('   GAP', g.unitId, g.missing.join(',')); process.exit(1); }
}
