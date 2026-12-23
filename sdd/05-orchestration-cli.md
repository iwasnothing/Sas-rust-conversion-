# 05 — Orchestration CLI & Composition Root (`opensas-app`)

## Scope & Traceability

- **Crate:** `rust/crates/opensas-app`
- **Binary:** `opensas-app`

## Behavioral Requirements

- **REQ-CLI-001**: `opensas-app` MUST support CLI flags:
  - `--input-dir <PATH>` (required): directory containing scenario input Parquet files (`<prog>__<table>.parquet`).
  - `--output-dir <PATH>` (required): directory where final Parquet outputs are written.
  - `--formats-dir <PATH>` (optional, default `trace/formats`): directory containing `PROC FORMAT` CNTLOUT Parquet catalogs (`armcd.parquet`).
  - `--dump-stages <PATH>` (optional): directory where every intermediate and final stage Parquet checkpoint is written.
  - `--temp-dir <PATH>` (optional): DuckDB out-of-core spill directory (`SET temp_directory = ...`).
  - `--memory-limit <LIMIT>` (optional, default `512MB`): DuckDB memory cap (`SET memory_limit = ...`).
  - `--stages <CSV>` (optional, default `all`): run all 12 stages or a comma-separated subset.
- **REQ-CLI-002**: `opensas-app` MUST use bundled DuckDB (`duckdb` crate with `features = ["bundled"]`), configure `temp_directory` and `memory_limit`, load `FormatCatalog` from `--formats-dir`, execute all 7 embedded `.sql` stages and all 5 Rust streaming steps in topological order, and emit structured JSON/line step-funnel logs (`step_id`, `out_table`, `out_nobs`, `elapsed_ms`) to stderr.
- **REQ-CLI-003**: `opensas-app` MUST exit `0` on full pipeline success and non-zero with a clear diagnostic message on missing inputs, invalid dates, or I/O errors.
- **REQ-CLI-004**: Workspace MUST compile cleanly with zero warnings and zero dead code under `cargo clippy --workspace --all-targets -- -D warnings -D dead_code`.
