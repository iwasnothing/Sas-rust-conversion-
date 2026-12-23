# SAS-to-DuckDB-SQL + Rust Conversion (`opensas` Migration)

> **Migrating legacy SAS without guessing:** converting SAS syntax is easy; preserving SAS semantics is where migrations silently fail.

This repository demonstrates an end-to-end migration of the **12 SAS test pipelines** from [`kirha-ai/opensas`](https://github.com/kirha-ai/opensas) (`tests/programs/`) — plus a full triage of all **3,814 conformance corpus programs** (`tests/corpus/`) and an automated **`PROC SQL` → DuckDB SQL transpiler & verifier** — built using the [`sas-trace-to-duckdb-rust`](.agents/skills/sas-trace-to-duckdb-rust/SKILL.md) Spec-Driven Development (SDD) skill.

---

## Why Legacy SAS Conversion Is Hard

Most SAS migrations stall for the same five reasons:

1. **Static code hides runtime reality.** Macros (`%MACRO`, `&var.`, `CALL SYMPUTX`, `PROC SQL INTO :var`) generate code dynamically. Reading raw `.sas` files without seeing the expanded runtime trace is guesswork.
2. **Subtle SAS semantics break naive rewrites:**
   - Missing values (`.` and `.A`–`.Z`) sort **strictly less than $-\infty$**, not at the end like standard SQL `NULL`s.
   - `ROUND()` uses **half-away-from-zero**, not IEEE-754 round-half-to-even.
   - Dates use the **`1960-01-01`** epoch, and clinical functions like `YRDIF(dob, firstdose, 'ACT/ACT')` compute exact leap-year fractions (not `days / 365.25`).
   - Character equality ignores trailing spaces; `PROC FORMAT` catalogs map ranges and `OTHER` fallbacks.
   - Even error handling has data semantics (e.g., a compile-time stopped `DATA` step must **not** overwrite an existing table on disk, yet still creates 0-row schemas for new outputs).
3. **The "100% pass in unit tests, broken in production" trap.** Teams translate pieces in isolation, leave unwired glue code, and discover schema/ordering drift only months later.
4. **Out-of-core scale.** SAS streams tables larger than RAM; naive in-memory rewrites hit OOM walls on production partitions.
5. **The SAS/STAT boundary.** Hand-porting proprietary statistical `PROC`s (`PROC MIXED`, `PROC PHREG`, `PROC GENMOD`, `PROC LOGISTIC`) into general-purpose code is a trap—numerical parity is brutally expensive to maintain.

---

## Why DuckDB SQL + Rust Instead of Python?

Python (pandas/Polars/PySpark) works well for prototyping, but for production regulatory and batch pipelines, **DuckDB SQL + Rust** provides a cleaner architecture:

- **SQL-first for set-based SAS (`PROC SQL`, `PROC SORT`, `PROC DATASETS`, aggregations):** Declarative DuckDB `.sql` stages are concise, auditable by analysts, support `NULLS FIRST` natively, and spill out-of-core to disk (`SET temp_directory`, `SET memory_limit`) without needing a distributed cluster.
- **Rust for stateful row-by-row `DATA` steps & SAS compatibility:** When SAS relies on PDV state, custom date/age math (`YRDIF('ACT/ACT')`), `CATX`, or `PROC FORMAT` catalogs, Rust gives us **strict compile-time types, zero-cost streaming performance, `-D dead_code` enforcement (no unwired islands), and a single self-contained binary**—no Python virtualenv drift, no GIL bottlenecks, and no silent `float64`/`object` coercion surprises.
- **Explicit sidecar cutline for stats:** Proprietary statistical `PROC`s stay routed to an explicit R/Python sidecar via Parquet handoff rather than being forced into native Rust.

---

## How We Overcame (and Bounded) the Challenges: Trace + Graphify + SDD

Instead of prompting an LLM to translate `.sas` files in isolation, this workspace follows the 4-mode workflow in [`.agents/skills/sas-trace-to-duckdb-rust/SKILL.md`](.agents/skills/sas-trace-to-duckdb-rust/SKILL.md):

1. **Mode 0 — Instrumented SAS Trace & Golden Parquet Capture (`trace/`, `fixtures/`):**
   - Non-invasively copy `.sas` scripts into `trace/instrumented/`, prepend SAS debug trace options (`options notes mprint mlogic symbolgen mcompilenote=all source source2 fullstimer msglevel=i;`), and inject bounded `TRACE_PDV` probes for row-level `DATA` steps.
   - Execute all 12 programs against the real `opensas` binary across **3 sanitized, zero-PII scenarios** (`normal`, `edge_nulls_dups`, `empty_partition`) via [`fixtures/gen_samples.py`](fixtures/gen_samples.py), capturing debug logs, `exec_trace.jsonl`, `warnings_audit.json`, `contents.json`, `formats/armcd.parquet`, **33 input Parquet files**, and **81 golden stage Parquet snapshots** (with `_sas_row_id` order preservation).
2. **Mode 1 — Deterministic Lineage + Graphify + Modular SDD (`graphify-out/`, `sdd/`):**
   - Pre-process SAS logs and sources into deterministic lineage (`trace/lineage.json`, `trace/lineage.md`, `trace/exec_trace.md`), build a **Graphify** knowledge graph (`graphify-out/GRAPH_REPORT.md`, `graph.json`), and author modular SDD specs (`sdd/00-overview-and-scope.md` through `06-corpus-triage-and-cutline.md`) with explicit `REQ-*` IDs, warning dispositions, and SQL vs. Rust vs. Sidecar cutlines.
3. **Mode 2 — Deterministic Parquet Differential Verification (`conformance-tests/`):**
   - Build [`conformance-tests/src/parquet_diff.rs`](rust/crates/conformance-tests/src/parquet_diff.rs) checking exact column names, types, row counts, null counts, row order (`_sas_row_id`), and float tolerances (`atol=1e-9, rtol=1e-9`), plus `proptest` invariants for SAS semantic traps.
4. **Mode 3 — Slice-by-Slice Build + Mandatory Full-DAG Wiring (`sql/`, `rust/`):**
   - Embed every `.sql` stage at compile time (`include_str!`), wire every Rust step and `FormatCatalog` into one CLI composition root (`opensas-app`), and enforce `cargo clippy --workspace --all-targets -- -D warnings -D dead_code` plus real-binary E2E Parquet parity.

---

## Verified Example: `kirha-ai/opensas` Conversion Results

We ran the full workflow against `kirha-ai/opensas` (`v0.9.2-7-gae194d75`):

### 1. Upstream Baseline & Debug Trace Capture
- Verified all **3,826** upstream SAS programs on `opensas` (**12/12** end-to-end programs + **3,814/3,814** corpus programs passing).
- Re-ran all 3,826 programs with debug trace logging enabled in **19.09s**, capturing **267,595 log lines** (`10,107` `MPRINT`, `115,039` `MLOGIC`, `115,770` `SYMBOLGEN`, `6,646` `NOTE`, `638` `WARNING`, `640` `ERROR`).

### 2. Full Migration of All 12 End-to-End Pipelines (`opensas/tests/programs/`)
- **7 Declarative DuckDB SQL Stages (`sql/01_*.sql`–`sql/07_*.sql`):** `csv_numsort`, `libname_dir`, `proc_datasets`, `sas7bdat_read`, `sql_bestfmt`, `sql_ordercase`, `xport_read`.
- **5 Stateful Rust Streaming Steps (`rust/crates/opensas-steps`):** `dm` (Clinical SDTM Demographics with `YRDIF('ACT/ACT')`, `1960-01-01` date engine, and `$ARMCD` Parquet format catalog), `infile_file`, `errgate_diskkeep`, `errgate_notreplaced`, and `errgate_stoppedschema`.
- **Verification:**
  - **28/28 Cargo workspace tests passing** (9 SAS compat unit tests, 3 `proptest` invariants, 7 SQL stage diffs, 5 Rust step diffs, 3 real-binary E2E runs, 1 corpus SQL suite).
  - **81/81 golden Parquet tables matched** across `normal`, `edge_nulls_dups`, and `empty_partition` within `atol=1e-9, rtol=1e-9`.
  - **36/36 execution trace funnel parity** (12/12 steps × 3 scenarios matched SAS table names and exact row counts), executing all 12 pipelines end-to-end in **~117 ms**.
  - **Zero warnings, zero dead code** under `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings -D dead_code`.

### 3. Honest Reality Check on the 3,814 Corpus Micro-Tests (`opensas/tests/corpus/`)
Rather than claiming "100% automated conversion of 3,814 files," [`sdd/06-corpus-triage-and-cutline.md`](sdd/06-corpus-triage-and-cutline.md) classifies all 3,814 corpus programs transparently:

- **1,126 (29.5%)** — SAS/STAT & analytical `PROC`s → **R/Python sidecar cutline** (excluded from native Rust)
- **895 (23.5%)** — Intentional syntax/runtime error or unsupported-feature tests (`expect-rc: 1/2/3`) → **Out of scope**
- **1,158 (30.4%)** — `DATA` step micro-tests, **246 (6.4%)** secondary Base PROCs, **131 (3.4%)** macro micro-tests, **2** ODS graphics
- **256 (6.7%)** — Clean `PROC SQL` tests (`expect-rc: 0`) → **Automated transpiler target batch**

Running our automated SAS `PROC SQL` → DuckDB SQL transpiler (`opensas-app --corpus-sql-dir`) over those 256 tests produced:
- **85 PASSED** (100% verified against `opensas` golden listings—including catching DuckDB float overflow `inf` needing to map to SAS missing `.`)
- **0 FAILED** (zero silent wrong answers)
- **171 explicitly skipped** with machine-readable reasons (`multi_output_listing`, embedded macros, `CALCULATED` aliases, `PROC CONTENTS` mixed steps) in [`trace/corpus_sql_results.json`](trace/corpus_sql_results.json).

---

## Repository Layout

```text
.
├── .agents/skills/sas-trace-to-duckdb-rust/SKILL.md   # Reusable migration skill
├── UPSTREAM_PIN.json                                  # Pinned upstream opensas commit & version
├── sas/                                               # Unmodified original 12 SAS programs (from opensas)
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
