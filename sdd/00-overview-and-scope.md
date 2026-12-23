# 00 — Overview, Scope, and Full DAG Wiring

## 1. Purpose & Upstream Pin

This workspace migrates all **12 end-to-end SAS programs** from `kirha-ai/opensas` (`tests/programs/`) into a single-binary, out-of-core **DuckDB SQL + Rust** workspace (`opensas-migrate`) verified against SAS golden Parquet snapshots captured in Mode 0 (`trace/` and `fixtures/`).

- **Upstream pin:** `UPSTREAM_PIN.json`
- **Execution traces:** `trace/exec_trace.md`, `trace/<scenario>/exec_trace.jsonl`, `trace/<scenario>/warnings_audit.json`
- **Lineage & Graphify:** `trace/lineage.json`, `trace/lineage.md`, `graphify-out/GRAPH_REPORT.md`

## 2. Stage Classification & Cutline

| SAS Program (`step_id`) | Target | Implementation Unit | Rationale |
| :--- | :--- | :--- | :--- |
| `csv_numsort` | **DuckDB SQL** | `sql/01_csv_numsort.sql` | Set-based `PROC SORT BY id` (`NULLS FIRST` matches SAS `. < -inf`). |
| `libname_dir` | **DuckDB SQL** | `sql/02_libname_dir.sql` | Set-based table pass-through from XPORT-exported Parquet. |
| `proc_datasets` | **DuckDB SQL** | `sql/03_proc_datasets.sql` | `UNION ALL` (`APPEND`) + `RENAME` (`x -> score`) + drop scratch `tmp`. |
| `sas7bdat_read` | **DuckDB SQL** | `sql/04_sas7bdat_read.sql` | Set-based table pass-through from SAS7BDAT-exported Parquet. |
| `sql_bestfmt` | **DuckDB SQL** | `sql/05_sql_bestfmt.sql` | `PROC SQL` grouped `AVG`/`SUM`/`AVG/3` with `ORDER BY g` and `BEST12.` parity. |
| `sql_ordercase` | **DuckDB SQL** | `sql/06_sql_ordercase.sql` | `PROC SQL` `CASE WHEN x > 20 THEN 1 ELSE 2 END` + `ORDER BY k, x NULLS FIRST`. |
| `xport_read` | **DuckDB SQL** | `sql/07_xport_read.sql` | Set-based table pass-through from XPORT-exported Parquet. |
| `dm` | **Rust Streaming** | `opensas-steps::dm_derive` | Stateful row derivation: `INPUT`/`PUT yymmdd10.` via `1960-01-01` SAS epoch, `YRDIF('ACT/ACT')`, `FLOOR`, `CATX`, `$ARMCD` format table lookup. |
| `infile_file` | **Rust Streaming** | `opensas-steps::infile_roundtrip` | Row-by-row `INFILE DLM=','` / `CATX` / `FILE` round-trip over Arrow batches. |
| `errgate_diskkeep` | **Rust Streaming** | `opensas-steps::errgate_diskkeep` | Preserves existing on-disk `survivor` when a compile-time `GOTO` error stops replacement (`rc=1` simulated cleanly as a step warning/gate). |
| `errgate_notreplaced` | **Rust Streaming** | `opensas-steps::errgate_notreplaced` | Preserves existing `keeper` while creating 0-row `fresh(fa, fb)` on compile-time stop. |
| `errgate_stoppedschema` | **Rust Streaming** | `opensas-steps::errgate_stoppedschema` | Preserves existing `keeper` while emitting all 14 zero-row compile-time schemas (`c1`–`c13`, `c3a`/`c3b`). |
| *(Statistical PROCs)* | **R/Python Sidecar** | *None in scope* | Zero proprietary statistical `PROC`s exist in `tests/programs/`. |

## 3. End-to-End DAG Wiring Diagram (`opensas-app`)

```mermaid
flowchart LR
    CLI["opensas-app CLI (--input-dir, --output-dir, --formats-dir, --dump-stages, --temp-dir, --memory-limit)"]
    DDB["Bundled DuckDB (temp_directory + memory_limit)"]
    FMT["opensas-sas-compat (formats/armcd.parquet + SAS rules)"]

    CLI --> DDB
    CLI --> FMT

    DDB --> S01["sql/01_csv_numsort.sql -> csv_numsort__sorted"]
    DDB --> S02["sql/02_libname_dir.sql -> libname_dir__te"]
    DDB --> S03["sql/03_proc_datasets.sql -> proc_datasets__proc_datasets"]
    DDB --> S04["sql/04_sas7bdat_read.sql -> sas7bdat_read__te"]
    DDB --> S05["sql/05_sql_bestfmt.sql -> sql_bestfmt__sql_bestfmt"]
    DDB --> S06["sql/06_sql_ordercase.sql -> sql_ordercase__sql_ordercase"]
    DDB --> S07["sql/07_xport_read.sql -> xport_read__te"]

    FMT --> R01["opensas-steps::dm_derive -> dm__dm"]
    DDB --> R01
    DDB --> R02["opensas-steps::infile_roundtrip -> infile_file__people"]
    DDB --> R03["opensas-steps::errgate_diskkeep -> errgate_diskkeep__survivor"]
    DDB --> R04["opensas-steps::errgate_notreplaced -> keeper + fresh"]
    DDB --> R05["opensas-steps::errgate_stoppedschema -> keeper + c1..c13"]

    S01 & S02 & S03 & S04 & S05 & S06 & S07 & R01 & R02 & R03 & R04 & R05 --> OUT["Parquet Stage Checkpoints & Final Outputs"]
```

## 4. Warnings Audit Disposition (`trace/normal/warnings_audit.json`)

All 33 entries in `warnings_audit.json` originate exclusively from the 3 intentional `errgate_*` programs (`ERROR: label nowhere is not defined`, `ERROR: The variable nope...`, `ERROR: No input data sets available for WHERE...`, `ERROR: Character length cannot be used with numeric variable i.`, `ERROR: The LEAVE statement is not valid outside of a DO loop.`, and `WARNING: Data set ... was not replaced because this step was stopped`).

- **Disposition:** **Reproduce exact SAS output semantics** (preserve existing members untouched; emit 0-row compile-time schemas for new members; emit structured step log warning events).

## 5. Explicit Non-Goals

- Proprietary SAS/STAT procedures (`PROC MIXED`, `PROC PHREG`, `PROC GENMOD`, `PROC LOGISTIC`).
- Legacy ODS HTML/RTF/PDF report styling.
- Arbitrary runtime SAS compiler/interpreter emulation (covered by `opensas` itself, not a migrated pipeline).
