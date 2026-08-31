/**
 * Canonical source extraction for Local AI Mastery Studio.
 *
 * The two curriculum HTML files are build-time artefacts that inject their data
 * as top-level `const NAME = <json literal>;` statements on a single line.
 * We extract those literals verbatim and JSON.parse them. We deliberately do NOT
 * evaluate the script: nothing from the source file is ever executed.
 */
import fs from 'node:fs';
import crypto from 'node:crypto';

export const CONST_NAMES = ['META', 'PHASES', 'CURRICULUM', 'OUTCOMES'];

/** Extract a single-line `const NAME = <literal>;` JSON payload. */
export function extractConst(src, name) {
  const re = new RegExp('^const ' + name + ' = (.*);$', 'm');
  const m = src.match(re);
  if (!m) throw new Error(`source constant ${name} not found`);
  try {
    return JSON.parse(m[1]);
  } catch (e) {
    throw new Error(`source constant ${name} is not valid JSON: ${e.message}`);
  }
}

export function sha256(buf) {
  return crypto.createHash('sha256').update(buf).digest('hex');
}

/** Stable hash of an object, independent of key order. */
export function stableHash(obj) {
  const canon = (v) => {
    if (Array.isArray(v)) return v.map(canon);
    if (v && typeof v === 'object') {
      return Object.keys(v).sort().reduce((a, k) => { a[k] = canon(v[k]); return a; }, {});
    }
    return v;
  };
  return sha256(JSON.stringify(canon(obj)));
}

/** Strip HTML tags and normalise entities/whitespace to plain text. */
export function toText(html) {
  if (html == null) return '';
  return String(html)
    .replace(/<br\s*\/?>/gi, ' ')
    .replace(/<[^>]+>/g, '')
    .replace(/&nbsp;/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/\s+/g, ' ')
    .trim();
}

export function readSource(filePath) {
  const bytes = fs.readFileSync(filePath);
  const src = bytes.toString('utf8');
  const data = {};
  for (const n of CONST_NAMES) data[n] = extractConst(src, n);
  return {
    filePath,
    bytes: bytes.length,
    sha256: sha256(bytes),
    meta: data.META,
    phases: data.PHASES,
    curriculum: data.CURRICULUM,
    outcomes: data.OUTCOMES,
  };
}
