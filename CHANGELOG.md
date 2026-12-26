# Changelog

## Unreleased

## 1.0.0-rc.3 — 2026-12-26

- Align all six SDK profiles with Portolan Conformance v0.8.0.
- Require sibling `README.md` and `AGENTS.md` files for written Catalogs and Collections.
- Generate canonical `describedby` and `agents` documentation links.
- Preserve tolerant reading and traversal behavior.
- Pass all 123 shared conformance cases.

## 1.0.0-rc.2 — 2026-12-03

- Make arbitrary JSON number precision an explicit default feature.
- Reject disconnected and cyclic authoring graphs.
- Replace stale managed structural links while preserving opaque metadata.
- Add tolerant traversal with structured diagnostics.
- Pass all 115 Portolan Conformance v0.7.0 cases.

## 1.0.0-rc.1 — 2026-11-29

- Pass the shared read, resource-resolution, compatibility, metadata-validation, and write profiles.
- Add scoped Portolan 0.2.0 and 0.3.0 metadata validation.
- Complete edit and round-trip adapter delegation.
- Enforce formatting, Clippy, tests, coverage, audit, package, and consumer gates.

## 0.1.0 — kickoff baseline

- Initial native read and authoring APIs, optional HTTP transport, graph editor and storage-independent planner.
- Initial conformance adapter, smoke tests, documentation and CI.
- Compilation and full conformance verification were pending at this baseline.
