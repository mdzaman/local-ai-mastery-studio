# Contributing

Start with `npm run gate` (no install) and `cargo test --workspace` — both must
stay green. The no-gap curriculum gate is the heart of the project: any change
that drops a source step, objective, vocabulary term, resource, build task or
capstone from coverage fails CI by design.

- Lab recipes are generated (`node packages/curriculum-importer/src/generate-recipes.mjs`), never hand-edited; the Rust engine refuses recipes whose integrity hash does not match.
- New privileged operations are new typed variants in `studio-core/src/commands.rs`, with tests, never new process spawns.
- Platform-specific code goes behind the `studio-platform` traits (ADR 0010).
- ADRs document any decision that constrains future work; add one when you make one.
