/**
 * Validates every generated traceability row against the published JSON Schema.
 *
 * Uses a deliberately small, dependency-free validator (ADR 0008) covering the
 * subset of JSON Schema the row schema actually uses. It is strict about the
 * things that matter here — required keys, enums, no stray properties — and
 * fails loudly on any schema keyword it does not understand, so the schema
 * cannot quietly grow past what this checker enforces.
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runImport } from '../packages/curriculum-importer/src/import.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SCHEMA_DIR = path.join(REPO, 'packages/manifest-schema/schemas');

const SUPPORTED = new Set(['$schema', '$id', 'title', 'description', 'type', 'required',
  'additionalProperties', 'properties', 'enum', 'items', 'minItems', 'minimum', 'maximum',
  'minLength', 'const', 'pattern', '$defs', '$ref', 'default']);

function typeOk(v, t) {
  const types = Array.isArray(t) ? t : [t];
  return types.some((tt) => (
    tt === 'null' ? v === null :
    tt === 'array' ? Array.isArray(v) :
    tt === 'integer' ? Number.isInteger(v) :
    tt === 'number' ? typeof v === 'number' :
    tt === 'object' ? v !== null && typeof v === 'object' && !Array.isArray(v) :
    typeof v === tt
  ));
}

function validate(schema, value, p, errs) {
  for (const k of Object.keys(schema)) {
    if (!SUPPORTED.has(k)) errs.push(`${p}: schema uses unsupported keyword "${k}"`);
  }
  if (schema.enum && !schema.enum.includes(value)) errs.push(`${p}: ${JSON.stringify(value)} not in enum`);
  if (schema.const !== undefined && value !== schema.const) errs.push(`${p}: expected const ${schema.const}`);
  if (schema.type && !typeOk(value, schema.type)) { errs.push(`${p}: expected type ${schema.type}, got ${Array.isArray(value) ? 'array' : value === null ? 'null' : typeof value}`); return; }
  if (typeof value === 'string') {
    if (schema.minLength != null && value.length < schema.minLength) errs.push(`${p}: shorter than minLength ${schema.minLength}`);
    if (schema.pattern && !new RegExp(schema.pattern).test(value)) errs.push(`${p}: does not match ${schema.pattern}`);
  }
  if (typeof value === 'number') {
    if (schema.minimum != null && value < schema.minimum) errs.push(`${p}: below minimum`);
    if (schema.maximum != null && value > schema.maximum) errs.push(`${p}: above maximum`);
  }
  if (Array.isArray(value)) {
    if (schema.minItems != null && value.length < schema.minItems) errs.push(`${p}: fewer than minItems ${schema.minItems}`);
    if (schema.items) value.forEach((v, i) => validate(schema.items, v, `${p}[${i}]`, errs));
  }
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
    for (const r of schema.required ?? []) {
      if (!(r in value)) errs.push(`${p}: missing required property "${r}"`);
    }
    if (schema.additionalProperties === false && schema.properties) {
      for (const k of Object.keys(value)) {
        if (!(k in schema.properties)) errs.push(`${p}: unexpected property "${k}"`);
      }
    }
    for (const [k, sub] of Object.entries(schema.properties ?? {})) {
      if (k in value && value[k] !== undefined) validate(sub, value[k], `${p}.${k}`, errs);
    }
  }
}

test('every traceability row validates against traceability-row.schema.json', () => {
  const schema = JSON.parse(fs.readFileSync(path.join(SCHEMA_DIR, 'traceability-row.schema.json'), 'utf8'));
  const { rows } = runImport();
  assert.ok(rows.length > 4000, 'expected the full traceability matrix');
  const errs = [];
  for (const r of rows) validate(schema, r, r.unitId, errs);
  assert.deepEqual(errs.slice(0, 20), [], `${errs.length} schema violations, first 20 shown`);
});

test('the validator is not vacuous — it rejects a malformed row', () => {
  const schema = JSON.parse(fs.readFileSync(path.join(SCHEMA_DIR, 'traceability-row.schema.json'), 'utf8'));
  const { rows } = runImport();
  const bad = { ...rows[0], actionType: 'definitely_not_a_type' };
  const errs = [];
  validate(schema, bad, 'probe', errs);
  assert.ok(errs.length > 0, 'a bad actionType must be rejected');

  const missing = { ...rows[0] };
  delete missing.validatorId;
  const errs2 = [];
  validate(schema, missing, 'probe', errs2);
  assert.ok(errs2.some((e) => e.includes('validatorId')), 'a missing validator must be rejected');
});

test('published schemas are parseable and self-describing', () => {
  for (const f of fs.readdirSync(SCHEMA_DIR).filter((x) => x.endsWith('.json'))) {
    const s = JSON.parse(fs.readFileSync(path.join(SCHEMA_DIR, f), 'utf8'));
    assert.ok(s.$id, `${f} needs an $id`);
    assert.ok(s.title, `${f} needs a title`);
    assert.ok(s.description, `${f} needs a description`);
  }
});
