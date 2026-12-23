# 06 — Full Corpus Triage & Cutline (3,814 `opensas/tests/corpus/*.sas` Files)

## 1. Machine-Readable Triage Artifact

Every `.sas` file in `/home/antigravity/opensas/tests/corpus/` (**3,814 files**) has been statically analyzed and paired with its Mode 0 debug trace summary (`/home/antigravity/opensas/trace-output/corpus_summary.jsonl`) in [`trace/corpus_triage.json`](../trace/corpus_triage.json).

## 2. Classification Breakdown (100% Accounted For)

| Cutline Bucket | File Count | % of Corpus | Migration Policy (`sas-trace-to-duckdb-rust`) |
| :--- | ---: | ---: | :--- |
| **`duckdb_sql` (Primary Target Batch)** | **256** | 6.7% | Automated SAS-to-DuckDB-SQL transpilation & differential verification wired into `opensas-steps` / `opensas-app` (`REQ-CORPUS-SQL-*`). |
| **`duckdb_sql_secondary`** | **246** | 6.4% | Set-based Base PROCs (`SORT`, `MEANS`, `SUMMARY`, `TRANSPOSE`, `DATASETS`, `APPEND`, `COPY`) — next candidate wave for DuckDB SQL transpilation. |
| **`rust_stateful_step`** | **1,158** | 30.4% | `DATA` step language-feature micro-tests (arrays, hash objects, PRX regex, `PUT` formatting). Deferred to per-pipeline migration when encountered in real jobs. |
| **`r_python_sidecar`** | **1,126** | 29.5% | SAS/STAT & analytical procedures (`FREQ`, `UNIVARIATE`, `CORR`, `REG`, `GENMOD`, `GLM`, `CALIS`, `LIFETEST`, `POWER`, `SURVEY*`, etc.). Explicitly excluded from native Rust per skill cutline—route via R/Python sidecar + Parquet handoff. |
| **`out_of_scope_error_or_gap`** | **895** | 23.5% | Intentional compiler error (`expect-rc: 1`: 532), unsupported-feature gap (`expect-rc: 2`: 361), or `ABORT` (`expect-rc: 3`: 2) tests. |
| **`out_of_scope_macro_microtest`** | **131** | 3.4% | Macro-language quoting/preprocessor micro-tests (resolved at Mode 0 trace time via `MPRINT`/`MLOGIC`/`SYMBOLGEN`, not ported to Rust). |
| **`out_of_scope_ods_graphics`** | **2** | 0.1% | ODS Graphics / `PROC SGSCATTER` SVG rendering tests. |
| **Total** | **3,814** | **100.0%** | **0 unmapped files** |

## 3. Target Batch Requirements (`REQ-CORPUS-SQL-001..004`)

- **REQ-CORPUS-SQL-001**: `opensas-steps::corpus_sql` MUST parse self-contained `PROC SQL` corpus programs containing `DATA ...; INPUT ...; DATALINES; ... ; RUN;` setup blocks, `PROC SQL; CREATE TABLE ... / INSERT INTO ... / SELECT ...; QUIT;` statements, and `PROC PRINT` listing checks.
- **REQ-CORPUS-SQL-002**: The transpiler MUST translate SAS SQL idioms into valid DuckDB SQL:
  - `CALCULATED <alias>` references in `SELECT` / `WHERE` / `ORDER BY`
  - SAS `EQ`/`NE`/`LT`/`LE`/`GT`/`GE`, `^=`, `~=`, `AND`/`OR`/`NOT`
  - SAS functions (`MISSING(x)` -> `x IS NULL`, `UPCASE` -> `UPPER`, `LOWCASE` -> `LOWER`, `STRIP` -> `TRIM`, `CATX` -> `CONCAT_WS`, `SUBSTR(s, pos, len)` -> `SUBSTRING(s, pos, len)`, `INT(x)` -> `TRUNC(x)`, `MEAN(x)` -> `AVG(x)`, `NMISS(x)` -> `COUNT(*) - COUNT(x)`, `FREQ(x)` / `N(x)` -> `COUNT(x)`, `COMPRESS`, `COALESCEC` -> `COALESCE`)
  - SAS `OUTER UNION CORR` -> `UNION ALL BY NAME`, `UNION CORR` -> `UNION BY NAME`
  - SAS table/column format/label modifiers (`format=...`, `label=...`, `length=...`) stripped cleanly from DDL/SELECT lists
  - `PROC SQL NOPRINT;` / `CREATE TABLE ... AS SELECT ...;` / `CREATE VIEW ... AS SELECT ...;` / `INSERT INTO ... VALUES ...` / `UPDATE ...` / `DELETE FROM ...` / `ALTER TABLE ...` / `DROP TABLE ...`
  - Missing-first `ORDER BY` (`NULLS FIRST`)
- **REQ-CORPUS-SQL-003**: Unsupported SAS-only SQL features (e.g., `SELECT ... INTO :macrovar`, `DICTIONARY.*` metadata views, `%MACRO` loops inside `PROC SQL`, `FEEDBACK`, `VALIDATE`, `DESCRIBE TABLE`, `CONTAINS` operator with macro vars, `RESET`, `MONOTONIC()`, `WORK.` library edge cases) MUST be classified cleanly as `Skipped(reason)` rather than silently producing wrong results.
- **REQ-CORPUS-SQL-004**: `opensas-app` MUST wire the corpus SQL transpiler & verifier via `--corpus-sql-dir <PATH>` (and report exact `passed / failed / skipped` counts), and `conformance-tests/tests/corpus_sql.rs` MUST verify zero regressions and 100% parity on all transpiled queries against `opensas` golden outputs (`tests/corpus/*.txt`).
