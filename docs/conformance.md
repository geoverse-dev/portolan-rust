# Conformance

The test adapter uses Portolan Conformance `v0.5.0`. It delegates to public
Rust APIs and contains no fixture answers.

Run `make conformance` to check read, resource resolution, compatibility,
metadata validation, writing, and traversal resilience. The six profiles
contain 109 cases. Reports are generated under `artifacts/conformance/`. Git
ignores them and CI uploads them as workflow artifacts.

A pass covers only the selected shared fixtures. The validation API does not replace Rashid.
