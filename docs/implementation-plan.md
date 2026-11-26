# Kickoff plan

Reference implementations: Python bf0c8f548bfd0492f7248a487ac105436bb4b553; Java 61691953a7d8088023ced33057c296c9317833fe; conformance 6eea5c59d9fbe153397aa8d52a3db1a35ee701cb. These are observed repository revisions, not verified release tags.

1. Read parity: run pinned Read Profile; fix transport errors, URI semantics, recursion, asset classification and JSON fidelity. Add optional Rust HTTP transport and tests for redirects and HTTP errors.
2. Write parity: inspect Python adapter and all pinned fixture requests; complete edit and round-trip protocol mapping; run W01–W15 then W16–W22/R01–R04 then W23–W36/R05–R08. Preserve unknown fields and documentation; test graph ownership, stale links, path safety and deterministic output. Do not change expected fixtures to accommodate SDK defects.
3. Registry parity: port registry entry loading and safe snapshot download from Python/Java, with explicit transport, same-origin redirects, staging, lock, path containment and atomic publication tests. Basic structural validator parity is separate from normative Rashid.
4. Release: API review, dependency audit, coverage >=85%, CI conformance reports, Cargo package smoke test and docs. Keep runtime independent of CLI, Rashid and conformance. No release without explicit approval.

Current status: initial read/author/edit/plan source and unexecuted smoke tests, incomplete full parity. Treat this as an engineering starting point, not a finished port.
