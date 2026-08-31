# ADR 0008 — The curriculum toolchain has no third-party dependencies

- Status: Accepted
- Date: 2026-08-30

## Context
The importer parses two untrusted-by-default HTML files and produces the
artefact that every downstream coverage claim rests on.

## Decision
The importer and its tests use only the Node standard library (`node:test`,
`node:crypto`, `node:fs`). The curriculum data is extracted by matching the
build-time `const NAME = <json literal>;` lines and `JSON.parse`-ing them. The
source script is never evaluated.

## Consequences
- `node --test "tests/*.test.mjs"` runs on a clean machine with no install step, so the coverage gate cannot be blocked by a broken lockfile.
- No supply-chain surface on the component that establishes trust in everything else.
- Cost: no test-framework conveniences. Acceptable for this scope.
