---
name: sas-trace-to-duckdb-rust
description: Migrate legacy SAS pipelines to a hybrid DuckDB SQL + Rust workspace using instrumented SAS debug logging, detailed execution traces (MPRINT/MFILE/VMACRO/PDV probes), Parquet sample dataset generation and verification, Graphify knowledge graphs, modular Spec-Driven Development (SDD), and fully wired end-to-end execution.
---

# SAS-to-DuckDB-SQL + Rust SDD Migration Skill

A reusable agent skill for converting legacy SAS codebases (`.sas`, macros, `DATA` steps, `PROC SQL`, `PROC FORMAT`, and batch DAGs) into a fast, out-of-core, single-binary **DuckDB SQL + Rust** workspace using **instrumented SAS debug logging**, **detailed execution traces**, **sample Parquet datasets + golden verification**, **Graphify**, **Spec-Driven Development (SDD)**, and **mandatory full-system wiring**.

## When to Use

Use this skill when:
- Instrumenting a copy of a SAS program with debug logging and step/PDV trace probes to capture detailed execution traces, runtime macro values, `PROC CONTENTS` metadata, `PROC FORMAT` catalogs, and Parquet stage snapshots (`capture-trace`).
- Mapping expanded SAS code, execution traces, table lineage, and business docs with Graphify into modular SDD specs (`extract-spec`).
- Generating seeded sample Parquet datasets, SAS semantic unit tests, stage-level Parquet differential tests, and real-binary end-to-end verification tests (`generate-tests`).
- Implementing embedded DuckDB `.sql` stages, a Rust `sas-compat` layer, and streaming Rust/Arrow stateful steps, then wiring **all slices and components** together in `<project>-app` and verifying end-to-end Parquet parity (`implement-rust`).
- Syncing an existing DuckDB + Rust port when upstream SAS jobs change (`sync-upstream`).

Do **not** use this skill to port proprietary statistical `PROC`s (`PROC MIXED`, `PROC PHREG`, `PROC GENMOD`, `PROC LOGISTIC`) natively into Rust—route those steps to an explicit R or Python sidecar via Parquet handoff in `sdd/00-overview-and-scope.md`.

## Core Principles

1. **Dynamic Execution Trace + Static Source (Never Guess Macros or PDV State)**: Static parsing of `.sas` files misses runtime macro expansion (`%MACRO`, `&var.`, `CALL SYMPUTX`, `PROC SQL ... INTO :var`), implicit type conversions, and Program Data Vector (PDV) state transitions. Always ground specs in **both** raw `.sas` source and captured debug logs + structured execution traces across multiple representative sample scenarios.
2. **Non-Invasive Debug Instrumentation**: Never modify production `.sas` files in place. Always generate an instrumented copy under `trace/instrumented/` solely for sample-dataset execution tracing.
3. **SQL-First, Rust for Stateful Row Loops**: Convert set-based SAS (`PROC SQL`, `PROC SORT`, `PROC SUMMARY`, `PROC TRANSPOSE`, windowable `FIRST.`/`LAST.`) into declarative, auditable **DuckDB `.sql` stages**. Reserve **Rust streaming over Arrow (`duckdb-rs` + `arrow-rs`)** strictly for stateful row-by-row `DATA` steps (`RETAIN`, duplicate-key `MERGE`, conditional multi-table `OUTPUT`, custom state machines).
4. **Preserve SAS Semantics Explicitly**: Centralize SAS-specific rules in `<project>-sas-compat` (missing-as-$-\infty$ ordering, half-away-from-zero `sas_round`, `1960-01-01` date/datetime epochs, trailing-space-trimmed string equality, and `PROC FORMAT` lookup tables).
5. **Parquet + Sidecar Metadata Parity**: Parquet is the standard data and golden-fixture format, paired with `schema_meta.json` and `formats/*.parquet` so SAS special missing values (`.A`–`.Z`), attached formats, date epochs, and row order (`_sas_row_id`) are never silently lost.
6. **No Unwired Islands (All Slices Must Be Wired Up)**: Passing isolated SQL or per-crate unit tests is never sufficient. Every `.sql` stage, `sas-compat` helper, format loader, Rust streaming step, and optional sidecar MUST be wired together inside `<project>-app` with bundled DuckDB (disk-spill enabled) and verified by running the real compiled binary end-to-end on all sample datasets (`-D dead_code` clean).
7. **Strict PII & Production-Data Masking**: Never store real customer/patient/financial PII in `trace/`, `graphify-out/`, `sdd/`, or `fixtures/`. Always run `capture-trace` and `generate-tests` on synthetic or anonymized sample datasets.

## Prerequisite: Installing & Using Graphify

Before running `extract-spec` or `sync-upstream`, verify Graphify is installed (Python 3.11.5–3.14, `uv` or `pipx`, Apache-2.0):

```bash
uv tool install graphifyy
graphify --version
graphify install --project
```

Because `.sas` is not a built-in tree-sitter grammar in Graphify, this skill runs a **deterministic SAS trace & lineage pre-processor** first (producing `trace/lineage.json`, `trace/lineage.md`, and `trace/exec_trace.md` from `sas_debug.log` + `mfile.sas` + `exec_trace.jsonl` + `contents.json`), then feeds those structured artifacts alongside `.sas` files and business docs into Graphify.

## Target Output Layout

```text
<workspace>/
├── UPSTREAM_PIN.json             # Upstream SAS repo/path, commit/snapshot ID, SAS version, capture date
├── trace/                        # Mode 0 outputs (sanitized, multi-scenario)
│   ├── scenarios.json            # Parameterized scenarios run (normal, month-end, edge/null-heavy, empty)
│   ├── instrumented/             # Non-invasive instrumented copy of .sas scripts + %trace_step macro
│   ├── <scenario>/
│   │   ├── sas_debug.log         # Full debug log (MPRINT/MLOGICNEST/SYMBOLGEN/SOURCE2/MSGLEVEL=I)
│   │   ├── mfile.sas             # Macro-expanded SAS code captured via OPTIONS MPRINT MFILE
│   │   ├── exec_trace.jsonl      # Machine-parseable step events, row funnels, macro vars & PDV probes
│   │   ├── vmacro_snapshots.json # Runtime SASHELP.VMACRO dumps at macro entry/exit & CALL SYMPUTX
│   │   └── warnings_audit.json   # Extracted MSGLEVEL=I notes/warnings (implicit casts, MERGE ties, missing)
│   ├── exec_trace.md             # Consolidated human- & Graphify-readable execution trace summary
│   ├── contents.json             # DICTIONARY.COLUMNS / PROC CONTENTS metadata per stage
│   ├── lineage.json              # Deterministic Dataset -> Step -> Dataset + Macro call DAG
│   ├── lineage.md                # Human- and Graphify-readable lineage summary
│   └── formats/*.parquet         # Exported PROC FORMAT CNTLOUT lookup tables
├── graphify-out/                 # Generated by Graphify (GRAPH_REPORT.md, graph.json, graph.html)
├── sql/                          # Declarative DuckDB SQL stages (embedded at compile time)
│   ├── 01_<stage>.sql
│   └── 02_<stage>.sql
├── sdd/                          # Modular Spec-Driven Development bundle
│   ├── 00-overview-and-scope.md  # Full DAG wiring diagram, SQL vs. Rust vs. R/Python sidecar cutline
│   ├── 01-formats-and-schemas.md # Input/output schemas, PROC FORMAT catalogs, Parquet conversion rules
│   ├── 02-sql-stages.md          # Set-based stages mapped to DuckDB SQL
│   ├── 03-rust-stateful-steps.md # Stateful DATA steps mapped to Rust/Arrow streaming transforms
│   ├── 04-sidecars-optional.md   # Statistical PROCs deferred to R/Python sidecar (if any)
│   ├── 05-orchestration-cli.md   # Composition root wiring, CLI flags, DuckDB spill config, exit codes
│   ├── tests/
│   │   ├── traceability.md       # REQ-* -> TC-* / TC-E2E-* -> Parquet fixture -> Rust test matrix
│   │   ├── sample-datasets.md    # Seeded sample dataset catalog, edge-case coverage & verification rules
│   │   ├── e2e-test-cases.md     # Full-DAG binary E2E Parquet differential test specs
│   │   └── <slice>-test-cases.md # Per-slice and SAS semantic trap test specs
│   └── tasks.md                  # Ordered slice + mandatory final DAG wiring checklist
├── fixtures/                     # 100% sanitized, offline sample & golden Parquet datasets
│   ├── schema_meta.json          # SAS date columns, attached formats, special missing flags, sort keys
│   ├── gen_samples.py            # Deterministic seeded sample dataset generator (reproducible, zero PII)
│   ├── inputs/<scenario>/*.parquet
│   └── stages/<scenario>/<step>_<table_name>.parquet
└── rust/                         # Cargo workspace
    ├── Cargo.toml
    └── crates/
        ├── <project>-sas-compat/ # Pure Rust SAS semantics (missing < -inf, sas_round, 1960 dates, formats)
        ├── <project>-steps/      # Streaming Rust/Arrow transforms for stateful DATA steps + SQL runner
        ├── <project>-app/        # Composition root wiring ALL slices (bundled DuckDB + embedded sql/*.sql)
        └── conformance-tests/    # parquet_diff verifier, stage diff tests, proptests, real-binary e2e_*.rs
```

## Mode 0: `capture-trace`

Run this mode against the SAS environment using **2–4 sanitized/synthetic sample scenarios** (e.g., `normal`, `month_end`, `edge_nulls_dups`, and `empty_partition`) so every `%IF` macro branch is exercised.

### Steps

1. **Create an Instrumented Copy & Enable Full SAS Debug Logging**:
   - Copy target `.sas` scripts into `trace/instrumented/` (never edit production jobs in place).
   - Prepend the full debug logging header to the sample runner:
     ```sas
     proc printto log="&trace_dir./sas_debug.log" new; run;
     filename mprint "&trace_dir./mfile.sas";
     options mprint mfile mprintnest mlogic mlogicnest symbolgen
             mautolocdisplay source source2 fullstimer
             msglevel=i mergenoby=warn;
     ```
2. **Inject Structured Execution Trace Probes (`%trace_step` & Bounded PDV `PUTLOG`)**:
   - Add a reusable `%trace_step(step_id=, stage=, in_ds=, out_ds=)` helper macro into `trace/instrumented/trace_macros.sas` and invoke it at each `DATA` step, `PROC SQL` block, and macro boundary to append structured JSONL events to `trace/<scenario>/exec_trace.jsonl`:
     - Step metadata: `step_id`, `stage`, timestamp, `&SYSMACRONAME`, `&SYSCC`, `&SYSERR`, `&SQLRC`, `&SQLOBS`.
     - Row-count funnel: `in_nobs`, `out_nobs`, `out_nvars`, and `SORTEDBY` keys via `DICTIONARY.TABLES`.
     - Runtime macro variable snapshot: dump `SASHELP.VMACRO` (filtered to user/local scopes, excluding secrets) to `vmacro_snapshots.json` at macro entry/exit and after `CALL SYMPUTX` / `PROC SQL INTO :var`.
   - For complex stateful `DATA` steps (`RETAIN`, `LAG()`, `FIRST.`/`LAST.`, duplicate-key `MERGE`, conditional multi-table `OUTPUT`), inject a bounded `PUTLOG` PDV probe on sample/edge rows:
     ```sas
     if _N_ <= 25 or <edge_case_condition> then
       putlog "TRACE_PDV|step=&step_id.|n=" _N_ "|" _ALL_;
     ```
3. **Export Schema & `PROC FORMAT` Catalogs**:
   - Export `DICTIONARY.COLUMNS` (library, memname, name, type, length, format, informat, label, sortedby) to `trace/contents.json`.
   - Export every active format catalog via `PROC FORMAT LIB=<lib> CNTLOUT=<out>;` and convert to `trace/formats/*.parquet`.
4. **Capture Stage-Boundary Parquet Snapshots**:
   - Export input datasets and key intermediate/final `WORK` and `LIBNAME` tables to `fixtures/inputs/` and `fixtures/stages/` as Parquet (via SAS Viya Parquet engine, `pyreadstat` + Polars/DuckDB, or DuckDB `read_stat`).
   - **Mandatory Parquet Fidelity Rules**:
     - Record any columns using SAS special missing values (`.A`–`.Z`, `._`) in `fixtures/schema_meta.json` and export a companion `<col>__sas_miss` string column if SAS logic branches on them.
     - Convert SAS `1960-01-01` date/datetime numerics explicitly into typed Parquet `DATE32` / `TIMESTAMP` and document exact column mappings in `schema_meta.json`.
     - Preserve original observation order by adding a synthetic `_sas_row_id` column on golden stage snapshots used to verify `RETAIN`, `LAG()`, `FIRST.`/`LAST.`, or `PROC SORT NODUPKEY`.
5. **Parse Debug Logs & Compile Execution Trace Report (`exec_trace.md` + `warnings_audit.json`)**:
   - Parse `sas_debug.log`, `exec_trace.jsonl`, and `vmacro_snapshots.json` to emit:
     - `trace/<scenario>/warnings_audit.json`: every `WARNING:` and high-signal `NOTE:` (`Character values have been converted to numeric`, `Missing values were generated`, `MERGE statement has more than one data set with repeats of BY values`, `Variable ... is uninitialized`, `Division by zero`).
     - `trace/exec_trace.md`: step-by-step execution sequence, row-count funnel, resolved macro values, PDV state transition samples, and flagged warnings.
6. **PII & Secret Sanitization Gate**:
   - Verify zero real PII, credentials, or internal hostnames/paths remain in `trace/` or `fixtures/`. Record capture metadata in `UPSTREAM_PIN.json`.

## Mode 1: `extract-spec`

Run this mode after `capture-trace` completes.

### Steps

1. **Build Deterministic SAS Lineage Map (Pre-Graphify Step)**:
   - Parse `trace/<scenario>/mfile.sas`, `trace/<scenario>/exec_trace.jsonl`, raw `.sas` sources, and `trace/contents.json` to emit `trace/lineage.json` and `trace/lineage.md`:
     - Every `LIBNAME`, `%INCLUDE`, `%MACRO` definition, autocall source (`MAUTOLOCDISPLAY`), and call site.
     - Every `DATA` / `SET` / `MERGE` / `PROC SQL` / `PROC SORT` / `PROC SUMMARY` / `PROC TRANSPOSE` step with exact input/output tables, row-count funnels, `BY` keys, and resolved macro parameters.
     - Flag any unexecuted `%IF` macro branches found in raw `.sas` that did not appear in any scenario's `mfile.sas` so they are added as a Mode 0 / Mode 2 scenario or explicitly documented.
2. **Build & Verify the Graphify Knowledge Graph (HARD BLOCKING GATE)**:
   - Run `graphify . --mode deep` **synchronously** over the raw `.sas` files, `trace/lineage.md`, `trace/exec_trace.md`, `trace/contents.json`, and business docs/data dictionaries, and wait for exit code `0`. Do **not** background it or begin writing `sdd/*.md` before completion.
   - Verify `graphify-out/graph.json` and `graphify-out/GRAPH_REPORT.md` exist, are non-empty, and contain populated nodes, edges, and Leiden communities.
   - **Fail closed**: If Graphify fails or produces an empty graph, **STOP and report the error**—do not silently fall back to greps.
3. **Classify Stages & Define DAG Wiring Plan**:
   - Using `trace/lineage.json`, `trace/exec_trace.md`, and Graphify communities, classify every SAS step into one of four targets in `sdd/00-overview-and-scope.md` and include an **explicit end-to-end DAG wiring diagram** showing how every stage connects in `<project>-app`:
     - **DuckDB SQL (`sql/*.sql`)**: `PROC SQL`, joins, filters, aggregations, `PROC SORT`, `PROC TRANSPOSE`, and windowable `DATA` steps.
     - **Rust Streaming (`<project>-steps`)**: Stateful `RETAIN` / `MERGE` (many-to-many) / multi-table `OUTPUT` / custom row state machines.
     - **R/Python Sidecar (Explicit Cutline)**: Proprietary statistical `PROC`s (`PROC MIXED`, `PROC PHREG`, `PROC LOGISTIC`, `PROC GENMOD`) invoked via Parquet handoff.
     - **Out-of-Scope / Deferred**: Legacy ODS styling or retired reports.
4. **Author Modular SDD Specs (`sdd/01-*.md` ... `05-*.md`)**:
   - Query `graphify query` / `graphify path`, then read the exact raw `.sas`, `mfile.sas`, `exec_trace.md`, and `warnings_audit.json` entries directly.
   - Every spec MUST include:
     - **Scope & Traceability**: `.sas` file paths, `mfile.sas` line ranges, `exec_trace.jsonl` step IDs, input/output tables, and Graphify node IDs.
     - **Behavioral Requirements**: Numbered `REQ-<SLICE>-<NNN>` clauses (`MUST`, `SHOULD`, `MAY`), explicitly resolving every warning/note captured in `warnings_audit.json` (reproduce exact SAS behavior vs. approved cleanup).
     - **SAS Semantic Traps Checklist**: Explicit rules for missing-value comparisons (`.` < $-\infty$), special missing codes (`.A`–`.Z`), `BY`-group tie-breaking, `RETAIN` / PDV transitions observed in `TRACE_PDV` logs, `1960-01-01` dates, trailing-space string equality, `sas_round` tie behavior, `PROC FORMAT` mappings, and exact numeric tolerances (`atol`, `rtol`).
     - **Data Contracts**: Input/output Parquet schemas referencing `trace/contents.json` and `fixtures/schema_meta.json`.
     - **Fixture Mapping**: 1-to-1 mapping from each `REQ-*` to `fixtures/stages/<scenario>/*.parquet`.
5. **Spec-vs-Graph & Trace Validation Gate (Audit & Auto-Fix)**:
   - Cross-check all `sdd/*.md` files against `trace/lineage.json`, `trace/<scenario>/warnings_audit.json`, and `graphify-out/graph.json`:
     - Every executed SAS step, intermediate table, `PROC FORMAT` catalog, `warnings_audit.json` anomaly, and Graphify Leiden community MUST be mapped to an active slice or **Explicit Non-Goals**.
     - Every dataset edge (`Step A -> Table X -> Step B`) MUST have matching output and input Parquet schemas between producer and consumer slices.
     - Every unexecuted macro branch flagged in Step 1 MUST be resolved or explicitly documented.
   - **Fix & Re-Verify**: Repair any missing step, edge, warning, format, or trap directly in `sdd/*.md` and re-run validation until zero unresolved discrepancies remain.
6. **Generate `sdd/tasks.md` & Stop for Human Review Gate**:
   - Emit an ordered task list (including the mandatory **Final DAG Wiring & Sample Dataset Verification** milestone) and pause for human approval of the SQL/Rust/sidecar cutline, warning dispositions, and numeric tolerances before Mode 2.

## Mode 2: `generate-tests`

Run this mode on approved specs **before** implementing SQL or Rust code. Mode 2 generates **both** the deterministic sample Parquet datasets (when additional scenarios are needed) and the full executable verification suite.

### Test Coverage Taxonomy

| Category | What to Generate | Target Location |
| :--- | :--- | :--- |
| **1. Seeded Sample Datasets (`samples`)** | Deterministic, zero-PII sample Parquet datasets matching `trace/contents.json` and `fixtures/schema_meta.json` across `normal`, `edge_nulls_dups`, `boundary_dates`, `unmapped_formats`, and `empty` scenarios (re-run through SAS Mode 0 when SAS is available to refresh golden stage outputs). | `fixtures/gen_samples.py`, `fixtures/inputs/<scenario>/*.parquet`, `sdd/tests/sample-datasets.md` |
| **2. SAS Semantic & Log-Warning Traps (`compat`)** | Unit tests for `.` < $-\infty$, `.A`–`.Z` handling, `sas_round` half-away-from-zero, `1960-01-01` date/datetime conversion, trailing-space string equality, `PROC FORMAT` range lookups, and every anomaly captured in `warnings_audit.json` (implicit casts, repeating `BY` keys, missing generation). | `crates/<project>-sas-compat/tests/` |
| **3. Stage Parquet Differential (`stage`)** | For every SQL and Rust stage, execute with `fixtures/inputs/` or upstream stage Parquet -> verify output against `fixtures/stages/<scenario>/<step>.parquet` (schema, row count, key uniqueness, null counts, `_sas_row_id` order, and `atol`/`rtol` numeric diff). | `conformance-tests/tests/stage_*.rs` |
| **4. Property Invariants (`proptest`)** | `proptest` checks for `sas_round`, date round-trips, format bucketing totality, and parser/transform panic-freedom on arbitrary data. | `crates/*/tests/proptests.rs` |
| **5. Full-DAG End-to-End (`e2e`)** | Spawn the real compiled `<project>-app` binary on every `fixtures/inputs/<scenario>/*.parquet` in an isolated temp dir, execute the entire wired DuckDB + Rust DAG with **zero internal mocks**, and run `parquet_diff` on every dumped stage checkpoint (`--dump-stages`) and final output Parquet table against SAS golden snapshots. | `sdd/tests/e2e-test-cases.md` + `conformance-tests/tests/e2e_*.rs` |

### Steps

1. **Generate & Verify Sample Datasets (`fixtures/gen_samples.py` + `sdd/tests/sample-datasets.md`)**:
   - Inspect `fixtures/inputs/` from Mode 0 and generate any missing synthetic edge-case Parquet scenarios (`empty`, `all_missing`, `duplicate_by_keys`, `special_missing`, `unmapped_formats`, `boundary_dates`) using a fixed random seed.
   - Verify every sample dataset against `fixtures/schema_meta.json` (exact column names, Arrow/Parquet types, non-zero edge-case row coverage, and zero PII).
   - Document every scenario, row count, edge cases covered, and golden stage pairing in `sdd/tests/sample-datasets.md`.
2. **Author Per-Slice & E2E Test Specs (`sdd/tests/<slice>-test-cases.md`, `sdd/tests/e2e-test-cases.md`)**:
   - Define each `TC-*` and `TC-E2E-*` case with exact input sample Parquet path, expected golden Parquet path, verification checks (schema, row count, null count, key uniqueness, `_sas_row_id` order, `atol`/`rtol`), and expected CLI exit code.
3. **Build the Reusable Parquet Verification Harness (`conformance-tests/src/parquet_diff.rs`)**:
   - Implement a deterministic verifier that checks:
     - Exact column names, order, and compatible Arrow/Parquet types.
     - Exact row count, key uniqueness, and per-column null/missing counts.
     - Exact match on strings/booleans/integers/dates and configurable `atol`/`rtol` tolerances on floats.
     - Actionable failure diagnostics printing the first 10 differing rows and max absolute/relative delta per column.
4. **Scaffold Compiling (Red) Rust Tests**:
   - Emit unit, property, stage differential, and real-binary `e2e_*.rs` tests tagged with `REQ-*` and `TC-*` / `TC-E2E-*` IDs.
   - Verify `cargo test --no-run` compiles cleanly (with minimal `todo!()` stubs if crates are not implemented yet) and `cargo test` fails cleanly (Red state).
5. **Update Traceability Matrix (`sdd/tests/traceability.md`)**:
   - Map every `REQ-*` -> `TC-*` / `TC-E2E-*` -> sample input & golden Parquet fixture -> Rust test path -> status (`RED | GREEN`).
   - Enforce **100% requirement coverage** and at least one `TC-E2E-*` test per sample scenario before Mode 3.

## Mode 3: `implement-rust`

Run Part A slice-by-slice, followed by the **mandatory Part B Full-System Integration, Wiring & Sample-Dataset Verification Pass**.

### Part A: Per-Slice Implementation & Incremental Wiring

1. **Slice 01 (`<project>-sas-compat`)**: Implement pure Rust SAS semantic helpers and `PROC FORMAT` Parquet loader; turn all `compat` and `proptest` tests Green.
2. **Slice 02 (`sql/*.sql` + SQL runner)**: Write clean, parameterized DuckDB SQL stages using explicit missing-value semantics and window functions; immediately connect them to `<project>-sas-compat` format tables and turn all SQL `stage_*.rs` Parquet diff tests Green.
3. **Slice 03 (`<project>-steps`)**: Implement stateful `DATA` steps (`RETAIN`, duplicate-key `MERGE`, multi-table `OUTPUT`) as streaming Rust transforms over DuckDB/Arrow batches (`duckdb-rs` + `arrow-rs`)—immediately wiring real input/output table handoffs with Slice 02 and turning all stateful `stage_*.rs` tests Green.
4. **Slice 04 (Optional Sidecar)**: If statistical `PROC`s are delegated to an R/Python sidecar, implement the real subprocess Parquet handoff and tolerance verification.

### Part B: Full DAG Integration, Wiring & Sample-Dataset Verification (MANDATORY)

Do **not** declare the migration complete until **all slices and components are wired together** and verified end-to-end:

1. **Wire All Slices in `<project>-app` (Composition Root)**:
   - Connect every component in one real execution pipeline according to `sdd/00-overview-and-scope.md`:
     - CLI flags (`--input-dir`, `--output-dir`, `--formats-dir`, `--dump-stages`, `--temp-dir`, `--memory-limit`) and structured step-level execution logging (mirroring the SAS row-count funnel for easy side-by-side audits).
     - Bundled DuckDB (`features = ["bundled"]`) configured with out-of-core disk spill (`SET temp_directory`, `SET memory_limit`).
     - `<project>-sas-compat` format table registration (`formats/*.parquet`) and custom SAS rules.
     - Every embedded `sql/*.sql` stage (`include_str!`) executed in exact topological DAG order.
     - Every streaming Rust/Arrow step in `<project>-steps` wired directly to upstream/downstream DuckDB tables (zero internal mocks or disconnected helper functions).
     - Optional R/Python sidecar invocation (if in scope) and final Parquet output writer.
   - Remove all temporary `todo!()`, `unimplemented!()`, and stub implementations across the entire workspace.
2. **Dead-Code & Unwired-Component Audit**:
   - Run `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings -D dead_code`.
   - Confirm every `.sql` file in `sql/`, every format helper in `<project>-sas-compat`, and every transform in `<project>-steps` is actually invoked from `<project>-app` along real execution paths (not only from unit tests).
3. **Full-DAG Sample Dataset Verification**:
   - Run `cargo test --workspace` including all `conformance-tests/tests/e2e_*.rs` tests.
   - Execute the real compiled `<project>-app` binary on every sample scenario (`fixtures/inputs/<scenario>/`) with `--dump-stages`, and verify via `parquet_diff.rs` that **every intermediate checkpoint and final output Parquet table** matches `fixtures/stages/<scenario>/*.parquet` within agreed `atol`/`rtol` tolerances.
   - Never weaken tolerances or delete generated assertions without updating `sdd/*.md` and logging the justification.
4. **Finalize Traceability**: Mark all `TC-*` and `TC-E2E-*` rows `GREEN` in `sdd/tests/traceability.md` and check off the Final DAG Wiring milestone in `sdd/tasks.md`.

## Mode 4: `sync-upstream`

Run this mode when upstream SAS jobs change:

1. Re-run Mode 0 (`capture-trace`) on an updated instrumented copy for affected sample scenarios and diff `mfile.sas`, `exec_trace.jsonl`, `warnings_audit.json`, `contents.json`, and `lineage.json` against the pinned trace.
2. Refresh Graphify **synchronously** with `graphify . --update` (wait for exit code `0`) and trace downstream dataset blast radius via `graphify path`.
3. Update impacted `sdd/*.md` slices (and `sdd/00-overview-and-scope.md` if DAG wiring changed), re-run the Mode 1 Step 5 Validation Gate, and update sample datasets + delta `TC-*` / `TC-E2E-*` tests via Mode 2.
4. Patch affected `.sql` / Rust crates, **re-wire `<project>-app` and cross-slice handoffs** via Mode 3 Part B, and update `UPSTREAM_PIN.json` only after `-D dead_code` and all stage + E2E sample-dataset Parquet differential tests pass.

## Verification Checklist

- [ ] Mode 0 ran an instrumented copy with full SAS debug options (`MPRINT`, `MFILE`, `MLOGICNEST`, `SYMBOLGEN`, `SOURCE2`, `MSGLEVEL=I`, `MERGENOBY=WARN`), `%trace_step` JSONL events, `VMACRO` snapshots, bounded `TRACE_PDV` probes, and `warnings_audit.json` with zero PII.
- [ ] `graphify-out/graph.json` and `GRAPH_REPORT.md` completed synchronously and passed the Mode 1 Step 5 Spec-vs-Graph & Trace Validation Gate with zero unmapped SAS steps, tables, or `warnings_audit.json` anomalies.
- [ ] Seeded sample Parquet datasets (`fixtures/inputs/<scenario>/`) are verified against `schema_meta.json`, cover all edge cases, and have matching golden verification tests in `sdd/tests/traceability.md`.
- [ ] Every `REQ-*` ID has at least one `TC-*` test and every sample scenario has a real-binary `TC-E2E-*` Parquet differential test (`e2e_*.rs`).
- [ ] All SAS semantic traps (`.` < $-\infty$, `.A`–`.Z`, `1960-01-01` dates, `sas_round`, trailing spaces, `PROC FORMAT`, `_sas_row_id` order) and debug-log warnings are explicitly tested.
- [ ] **All slices and components** (`.sql` stages, `sas-compat`, `steps`, optional sidecars, and CLI/DuckDB spill config) are wired through `<project>-app` with zero `todo!()` stubs and `cargo clippy --workspace --all-targets -- -D warnings -D dead_code` clean.
- [ ] All stage-level and full-DAG E2E Parquet differential tests pass on the real compiled binary across every sample scenario within agreed `atol`/`rtol` tolerances.
