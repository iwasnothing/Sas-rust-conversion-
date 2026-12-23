# Migration Tasks (`opensas-migrate`)

## Mode 0 & Mode 1 (Trace, Graphify & SDD)
- [x] Capture Mode 0 instrumented debug traces, PDV probes, warnings audit, and Parquet fixtures across `normal`, `edge_nulls_dups`, and `empty_partition`.
- [x] Build deterministic lineage (`trace/lineage.json`, `trace/lineage.md`) and run Graphify (`graphify-out/graph.json`, `graphify-out/GRAPH_REPORT.md`).
- [x] Author modular SDD specs (`sdd/00-*.md`..`05-*.md`) and pass Spec-vs-Graph & Trace validation (12/12 programs mapped, 33/33 warnings accounted for, 0 unexecuted macro branches).

## Mode 2 (Sample Datasets & Executable Red Tests)
- [x] Document sample dataset catalog (`sdd/tests/sample-datasets.md`), per-slice test specs, and E2E test specs (`sdd/tests/e2e-test-cases.md`).
- [x] Build `conformance-tests/src/parquet_diff.rs` deterministic Parquet differential verifier.
- [x] Scaffold compiling Red tests (`compat`, `proptest`, `stage_*.rs`, `e2e_*.rs`) and `sdd/tests/traceability.md`.

## Mode 3 Part A (Slice Implementation)
- [x] Slice 01: Implement `opensas-sas-compat` and turn all `compat` + `proptest` tests Green.
- [x] Slice 02: Implement `sql/01_*.sql`..`sql/07_*.sql` + SQL runner and turn all SQL `stage_*.rs` tests Green.
- [x] Slice 03: Implement `opensas-steps` streaming Arrow/DuckDB transforms (`dm_derive`, `infile_roundtrip`, `errgate_*`) and turn all stateful `stage_*.rs` tests Green.

## Mode 3 Part B (Mandatory Final DAG Wiring & Sample Dataset Verification)
- [x] Wire all slices, embedded SQL, `FormatCatalog`, and DuckDB spill config in `opensas-app`.
- [x] Pass `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings -D dead_code`.
- [x] Run `cargo test --workspace` and verify real-binary `opensas-app --dump-stages` Parquet parity across all 3 scenarios (`normal`, `edge_nulls_dups`, `empty_partition`).
- [x] Mark all `TC-*` and `TC-E2E-*` rows `GREEN` in `sdd/tests/traceability.md`.
