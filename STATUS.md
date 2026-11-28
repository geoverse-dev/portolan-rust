# SDK status

Status recorded on 28 November 2026 from branch `feat/rust-sdk-consolidation`.

## Implemented

- Native metadata reader with injectable local and optional HTTP transports.
- Scoped Portolan 0.2.0 and 0.3.0 metadata validation.
- Copy-on-write graph editing and deterministic Portolan 0.3.0 write plans.
- Documentation entries, explicit managed deletes, and round-trip fidelity.
- Arbitrary-precision JSON parsing through `serde_json`.

## Verification

| Gate | Result |
| --- | --- |
| Rust tests | 15 passed |
| Line coverage | 91.21% |
| Region coverage | 88.18% |
| Shared Conformance | 101 passed, 0 failed |
| Cargo audit | No vulnerability reported |
| Cargo package consumer | Compiles and runs from packaged source |
| MSRV | Rust 1.88 |

Run `make check-all` to repeat all local gates. Reports and package outputs are generated files.

## Limitations

- Validation covers the shared profile and does not replace Rashid.
- HTTP is synchronous and optional. Applications can provide another transport.
- The SDK does not read asset bytes or publish to storage.
- No crate version, tag, remote release, or publication is prepared by this status record.
