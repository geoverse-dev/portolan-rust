# Conformance

The test adapter uses Portolan Conformance revision `0f7f1b1c20be80e7705b2fe1a6e32b6ef26379a9`. It delegates to public Rust APIs and contains no fixture answers.

Run `make conformance` to check read, resource resolution, compatibility, metadata validation, and writing. Reports are generated under `artifacts/conformance/`. Git ignores them and CI uploads them as workflow artifacts.

A pass covers only the selected shared fixtures. The validation API does not replace Rashid.
