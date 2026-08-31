# Release process (macOS V1)

## Build
```bash
npm run gate                                   # curriculum coverage must be green
cargo fmt --all --check && cargo clippy --workspace --exclude studio-desktop -- -D warnings
cargo test --workspace --exclude studio-desktop
cd packages/web-ui && npm ci && npm run build && cd ../..
cd apps/desktop && npx tauri build --bundles app,dmg
```
Artifacts land in `target/release/bundle/macos/` (.app) and `.../dmg/`.
The daemon and CLI binaries (`aimasteryd`, `aimastery`) are copied into the
.app's `Contents/MacOS/` beside the shell binary by the bundle step below.

## Sign & notarize (requires an Apple Developer ID)
```bash
export APPLE_SIGNING_IDENTITY="Developer ID Application: <name> (<team>)"
cd apps/desktop && npx tauri build --bundles app,dmg   # tauri signs when the identity env is set
xcrun notarytool submit target/release/bundle/dmg/*.dmg --keychain-profile studio-notary --wait
xcrun stapler staple target/release/bundle/dmg/*.dmg
```
An unsigned build runs locally (right-click → Open). Unsigned DMGs may ship
only as **pre-releases**, clearly labelled unsigned with Gatekeeper
instructions; the stable V1 release gate requires signed + notarized.

## Publish
1. `shasum -a 256` every artifact into `checksums.txt`.
2. Attach: DMG, checksums, `docs/sbom/*` (dependency inventory), release notes.
3. Tag `v0.x.y`; GitHub Actions re-runs both gates on the tag.

## Upgrade & rollback
State lives in `~/Library/Application Support/LocalAIMasteryStudio` and is
forward-migrated by numbered SQLite migrations at daemon start; downgrading the
app against a newer schema refuses to start rather than corrupting. To roll
back: reinstall the previous DMG and restore the timestamped `studio.db` backup
Studio writes before each migration.
