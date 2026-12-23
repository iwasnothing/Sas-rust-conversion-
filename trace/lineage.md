# SAS Pipeline Lineage Map

- Upstream commit: `ae194d75cf935274d57349e7fc518a10001b9095`
- Engine: `opensas v0.9.2-7-gae194d75`
- Unexecuted `%IF` macro branches: `0`

| Step ID | Target | Constructs | Inputs | Outputs |
| :--- | :--- | :--- | :--- | :--- |
| `csv_numsort` | `duckdb_sql` | LIBNAME, PROC SORT BY id | inputs/csv_numsort__nums.parquet | stages/csv_numsort__sorted.parquet |
| `dm` | `rust_stateful_step` | DATA step, LENGTH, SET, CATX, INPUT/PUT yymmdd10., YRDIF ACT/ACT, FLOOR, UPCASE/STRIP, SELECT/WHEN, LABEL, DROP | inputs/dm__subjects.parquet, trace/formats/armcd.parquet | stages/dm__dm.parquet |
| `infile_file` | `rust_stateful_step` | DATA _NULL_, INFILE DLM=',', INPUT, CATX, FILE, PUT | inputs/infile_file__people.parquet | stages/infile_file__people.parquet |
| `libname_dir` | `duckdb_sql` | LIBNAME ACCESS=READONLY, DATA, SET (XPORT) | inputs/libname_dir__te.parquet | stages/libname_dir__te.parquet |
| `proc_datasets` | `duckdb_sql` | DATA/SET, PROC DATASETS, APPEND, MODIFY RENAME/LABEL/FORMAT, DELETE, CHANGE | inputs/proc_datasets__base.parquet, inputs/proc_datasets__extra.parquet, inputs/proc_datasets__tmp.parquet | stages/proc_datasets__proc_datasets.parquet |
| `sas7bdat_read` | `duckdb_sql` | LIBNAME (.sas7bdat), DATA, SET | inputs/sas7bdat_read__te.parquet | stages/sas7bdat_read__te.parquet |
| `sql_bestfmt` | `duckdb_sql` | DATA/SET, PROC SQL, AVG, SUM, GROUP BY, ORDER BY, BEST12. | inputs/sql_bestfmt__d.parquet | stages/sql_bestfmt__sql_bestfmt.parquet |
| `sql_ordercase` | `duckdb_sql` | DATA/SET, PROC SQL, CASE WHEN, ORDER BY CASE | inputs/sql_ordercase__d.parquet | stages/sql_ordercase__sql_ordercase.parquet |
| `xport_read` | `duckdb_sql` | LIBNAME, DATA, SET (XPORT) | inputs/xport_read__te.parquet | stages/xport_read__te.parquet |
| `errgate_diskkeep` | `rust_stateful_step` | DATALINES, PROC COPY, DATA (compile-time GOTO error) | inline DATALINES | stages/errgate_diskkeep__survivor.parquet |
| `errgate_notreplaced` | `rust_stateful_step` | DATALINES, DATA multi-output (compile-time GOTO error) | inline DATALINES | stages/errgate_notreplaced__keeper.parquet, stages/errgate_notreplaced__fresh.parquet |
| `errgate_stoppedschema` | `rust_stateful_step` | OPTIONS NOSYNTAXCHECK, 13 compile-time stopped DATA steps, KEEP=/DROP=/RENAME= | inline DATALINES | stages/errgate_stoppedschema__keeper.parquet, stages/errgate_stoppedschema__c1.parquet, stages/errgate_stoppedschema__c2.parquet, stages/errgate_stoppedschema__c3a.parquet, stages/errgate_stoppedschema__c3b.parquet, stages/errgate_stoppedschema__c4.parquet, stages/errgate_stoppedschema__c5.parquet, stages/errgate_stoppedschema__c6.parquet, stages/errgate_stoppedschema__c7.parquet, stages/errgate_stoppedschema__c8.parquet, stages/errgate_stoppedschema__c9.parquet, stages/errgate_stoppedschema__c10.parquet, stages/errgate_stoppedschema__c11.parquet, stages/errgate_stoppedschema__c12.parquet, stages/errgate_stoppedschema__c13.parquet |
