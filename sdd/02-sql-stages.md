# 02 — DuckDB SQL Stages (`sql/*.sql`)

## Scope & Traceability

- **SQL directory:** `sql/01_csv_numsort.sql` through `sql/07_xport_read.sql` (embedded via `include_str!` in `opensas-steps` / `opensas-app`)
- **Lineage reference:** `trace/lineage.json`

## Behavioral Requirements

- **REQ-SQL-001 (`sql/01_csv_numsort.sql`)**: Sort `csv_numsort__nums` by `id ASC NULLS FIRST, _sas_row_id ASC` (preserving SAS missing-first and stable tie order), re-emitting `_sas_row_id` via `ROW_NUMBER() OVER (...)`, output columns `(_sas_row_id, id, val)`.
  - Fixture: `fixtures/stages/<scenario>/csv_numsort__sorted.parquet`
- **REQ-SQL-002 (`sql/02_libname_dir.sql`)**: Pass through `libname_dir__te` preserving exact column order and `_sas_row_id`.
  - Fixture: `fixtures/stages/<scenario>/libname_dir__te.parquet`
- **REQ-SQL-003 (`sql/03_proc_datasets.sql`)**: Append `proc_datasets__extra` onto `proc_datasets__base` (`UNION ALL`), rename `x` to `score`, drop scratch table `proc_datasets__tmp`, and re-index `_sas_row_id` in base-then-extra order.
  - Fixture: `fixtures/stages/<scenario>/proc_datasets__proc_datasets.parquet`
- **REQ-SQL-004 (`sql/04_sas7bdat_read.sql`)**: Pass through `sas7bdat_read__te` preserving exact column order and `_sas_row_id`.
  - Fixture: `fixtures/stages/<scenario>/sas7bdat_read__te.parquet`
- **REQ-SQL-005 (`sql/05_sql_bestfmt.sql`)**: Compute `SELECT g, AVG(v) AS m, SUM(v) AS s, AVG(v) / 3.0 AS third FROM sql_bestfmt__d GROUP BY g ORDER BY g ASC NULLS FIRST`, with `_sas_row_id = ROW_NUMBER() OVER (ORDER BY g ASC NULLS FIRST)`. Float tolerance: `atol = 1e-9, rtol = 1e-9`.
  - Fixture: `fixtures/stages/<scenario>/sql_bestfmt__sql_bestfmt.parquet`
- **REQ-SQL-006 (`sql/06_sql_ordercase.sql`)**: Compute `SELECT x, CAST(CASE WHEN x > 20 THEN 1 ELSE 2 END AS DOUBLE) AS k FROM sql_ordercase__d ORDER BY CASE WHEN x > 20 THEN 1 ELSE 2 END ASC, x ASC NULLS FIRST, _sas_row_id ASC`. Note: in SAS, missing `.` is NOT `> 20`, so `NULL` maps to `k = 2` and sorts first within `k = 2`!
  - Fixture: `fixtures/stages/<scenario>/sql_ordercase__sql_ordercase.parquet`
- **REQ-SQL-007 (`sql/07_xport_read.sql`)**: Pass through `xport_read__te` preserving exact column order and `_sas_row_id`.
  - Fixture: `fixtures/stages/<scenario>/xport_read__te.parquet`

## SAS Semantic Traps Checklist

- `sql_ordercase`: SAS `NULL > 20` evaluates to false (`k = 2`), matching SQL `CASE WHEN x > 20 THEN 1 ELSE 2 END`. `ORDER BY k ASC, x ASC NULLS FIRST` ensures missing `x` sorts before negative numbers within `k = 2`.
- `sql_bestfmt`: `AVG(v)` and `SUM(v)` ignore missing (`NULL`) values identically in SAS `PROC SQL` and DuckDB SQL.
- Empty input partitions (`empty_partition`) MUST produce 0-row Parquet files with identical column names and Arrow types.
