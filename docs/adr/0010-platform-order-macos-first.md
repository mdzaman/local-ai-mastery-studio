# ADR 0010 — macOS first, with compile-level adapters for Linux and Windows

- Status: Accepted
- Date: 2026-08-30

## Context
Shipping three platforms at once triples the acceptance surface and delays a
usable V1. Shipping macOS with no seam for the others guarantees a rewrite.

## Decision
Release order is macOS → Linux → Windows. Apple Silicon is the primary target;
Intel Mac is supported with stated capability and performance limits. All
platform-specific behaviour sits behind a `studio-platform` trait
(`SystemInventory`, `InstallerProvider`, `SecretStore`, `ProcessSupervisor`,
`PathLayout`). Linux and Windows implementations must compile and pass their
unit tests from V1 onward, even while their acceptance tests are absent.

## Consequences
- A macOS-only assumption cannot leak into core logic, because the core only sees the trait.
- The V1 release gate requires the Linux and Windows adapters to build in CI.
- Cost: some indirection on macOS-only paths in V1.
