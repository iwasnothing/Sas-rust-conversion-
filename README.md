# SAS-to-DuckDB-SQL + Rust Conversion (`opensas` Migration)

A complete, end-to-end migration of the **12 SAS test pipelines** from [`kirha-ai/opensas`](https://github.com/kirha-ai/opensas) (`tests/programs/`) — plus a full triage of all **3,814 corpus programs** (`tests/corpus/`) and an automated **`PROC SQL` → DuckDB SQL transpiler & verifier** — built using the [`sas-trace-to-duckdb-rust`](.agents/skills/sas-trace-to-duckdb-rust/SKILL.md) Spec-Driven Development (SDD) skill.

## What Was Converted

1. **All 12 End-to-End SAS Pipelines (`opensas/tests/programs/`):**
   - **7 Declarative DuckDB SQL Stages (`sql/01_*.sql`–`sql/07_*.sql`, embedded via `include_str!`):**
     - `csv_numsort` (`PROC SORT BY id` with SAS missing-first `NULLS FIRST` ordering)
     - `libname_dir` (directory `LIBNAME` XPORT pass-through)
     - `proc_datasets` (`PROC DATASETS` `APPEND` + `MODIFY RENAME x=score` + `DELETE tmp` + `CHANGE`)
     - `sas7bdat_read` (`.sas7bdat` ingestion pass-through)
     - `sql_bestfmt` (`PROC SQL` grouped `AVG`/`SUM`/`AVG/3` with `BEST12.` formatting parity)
     - `sql_ordercase` (`PROC SQL` `ORDER BY CASE WHEN x > 20 THEN 1 ELSE 2 END, x NULLS FIRST`)
     - `xport_read` (`.xpt` ingestion pass-through)
   - **5 Stateful Rust Streaming Steps (`rust/crates/opensas-steps`):**
     - `dm` (Clinical SDTM Demographics derivation: `1960-01-01` date validation, `YRDIF(..., 'ACT/ACT')` age calculation, `CATX`, `UPCASE(STRIP(...))`, and `PROC FORMAT` `$ARMCD` Parquet lookup)
     - `infile_file` (`INFILE DLM=','` / `CATX` / `FILE` delimited text round-trip)
     - `errgate_diskkeep`, `errgate_notreplaced`, `errgate_stoppedschema` (SAS compile-time stopped-step semantics preserving existing members and emitting 0-row compile-time schemas)
2. **Full 3,814-File Corpus Triage & Automated `PROC SQL` Transpiler:**
   - Triaged 100% of `opensas/tests/corpus/*.sas` into [`trace/corpus_triage.json`](trace/corpus_triage.json) and [`sdd/06-corpus-triage-and-cutline.md`](sdd/06-corpus-triage-and-cutline.md).
   - Wired an automated SAS `PROC SQL` → DuckDB SQL transpiler and golden listing verifier (`opensas-steps::corpus_sql`) into `opensas-app` (**85/256** `PROC SQL` corpus tests verified passing with **0 failures** and 171 explicitly classified skips).

## How the SAS Migration Was Done

The migration follows the 4-mode workflow defined in [`.agents/skills/sas-trace-to-duckdb-rust/SKILL.md`](.agents/skills/sas-trace-to-duckdb-rust/SKILL.md):

1. **Mode 0 — Instrumented SAS Trace & Golden Parquet Capture (`trace/`, `fixtures/`):**
   - Non-invasively copied each `.sas` program into `trace/instrumented/`, prepended SAS debug trace options (`options notes mprint mlogic symbolgen mcompilenote=all source source2 fullstimer msglevel=i;`), and injected bounded `TRACE_PDV` probes for row-level `DATA` steps.
   - Executed all 12 programs against the real `opensas` binary across **3 sanitized, zero-PII scenarios** (`normal`, `edge_nulls_dups`, `empty_partition`) via [`fixtures/gen_samples.py`](fixtures/gen_samples.py), capturing debug logs, `exec_trace.jsonl`, `warnings_audit.json`, `contents.json`, `formats/armcd.parquet`, **33 input Parquet files**, and **81 golden stage Parquet snapshots** (with `_sas_row_id` order preservation).
2. **Mode 1 — Lineage, Graphify Knowledge Graph & Modular SDD (`graphify-out/`, `sdd/`):**
   - Built deterministic SAS lineage (`trace/lineage.json`, `trace/lineage.md`, `trace/exec_trace.md`) and ran Graphify (`graphify . --code-only && graphify cluster-only .`) to produce [`graphify-out/GRAPH_REPORT.md`](graphify-out/GRAPH_REPORT.md) and `graph.json`.
   - Authored modular SDD specifications ([`sdd/00-overview-and-scope.md`](sdd/00-overview-and-scope.md) through [`sdd/06-corpus-triage-and-cutline.md`](sdd/06-corpus-triage-and-cutline.md)) mapping every SAS step, warning, semantic trap, and requirement (`REQ-*`).
3. **Mode 2 — Sample Datasets & Deterministic Parquet Differential Suite (`conformance-tests/`):**
   - Built [`conformance-tests/src/parquet_diff.rs`](rust/crates/conformance-tests/src/parquet_diff.rs) to verify exact column names, types, row counts, null counts, row order (`_sas_row_id`), and float tolerances (`atol=1e-9, rtol=1e-9`).
   - Created traceable unit, `proptest`, per-stage differential, real-binary E2E, and corpus SQL conformance tests (`sdd/tests/traceability.md`).
4. **Mode 3 — Hybrid DuckDB SQL + Rust Implementation & Full DAG Wiring (`sql/`, `rust/`):**
   - **`opensas-sas-compat`**: Pure Rust SAS semantics (`.` < $-\infty$, `SasMissing`, half-away-from-zero `sas_round`, `1960-01-01` date engine, `sas_yrdif_act_act`, `sas_catx`, trailing-space `sas_str_eq`, `format_best12`, Parquet `FormatCatalog`).
   - **`opensas-steps`**: Embedded DuckDB `.sql` stage runner, Rust stateful steps, and automated `corpus_sql` transpiler/verifier.
   - **`opensas-app`**: Composition root CLI wiring all SQL stages, Rust steps, `FormatCatalog`, DuckDB out-of-core disk spill (`SET temp_directory`, `SET memory_limit`), `--dump-stages`, structured JSON step-funnel logging, and `--corpus-sql-dir`.

## Repository Layout

```text
.
├── .agents/skills/sas-trace-to-duckdb-rust/SKILL.md   # Reusable migration skill
├── UPSTREAM_PIN.json                                  # Pinned upstream opensas commit & version
├── trace/                                             # Mode 0 traces, lineage, formats, corpus triage
├── graphify-out/                                      # Graphify knowledge graph & report
├── sdd/                                               # Modular SDD specs & test report
│   └── tests/test-report.md                           # Full verification & trace parity report
├── fixtures/                                          # Sanitized sample inputs & 81 golden Parquet stages
├── sql/                                               # 7 declarative DuckDB SQL stages (embedded)
└── rust/                                              # Cargo workspace
    └── crates/
        ├── opensas-sas-compat/                        # Pure Rust SAS semantics & format catalog
        ├── opensas-steps/                             # SQL runner, stateful steps & corpus_sql transpiler
        ├── opensas-app/                               # Wired CLI composition root
        └── conformance-tests/                         # parquet_diff, stage_*, e2e_pipeline, corpus_sql
```

## Quick Start & Verification

Run the full test suite, formatting check, and dead-code clippy audit from `rust/`:

```bash
cd rust
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings -D dead_code
```

Run the wired `opensas-app` binary end-to-end on a scenario:

```bash
cd rust
cargo run --bin opensas-app -- \
  --input-dir ../fixtures/inputs/normal \
  --output-dir /tmp/opensas-out \
  --formats-dir ../trace/formats \
  --dump-stages /tmp/opensas-stages \
  --temp-dir /tmp/opensas-spill \
  --memory-limit 512MB
```

Run the automated `PROC SQL` corpus transpiler & verifier (when `opensas` is checked out at `/home/antigravity/opensas`):

```bash
cd rust
cargo run --bin opensas-app -- \
  --corpus-sql-dir /home/antigravity/opensas/tests/corpus \
  --corpus-triage ../trace/corpus_triage.json
```

See the full verification results and SAS-vs-Rust execution trace comparison in [`sdd/tests/test-report.md`](sdd/tests/test-report.md).
