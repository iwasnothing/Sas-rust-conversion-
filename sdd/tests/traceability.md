# Requirement-to-Test Traceability Matrix

| Requirement | Test Case(s) | Golden Parquet Fixture | Rust Test File | Status |
| :--- | :--- | :--- | :--- | :--- |
| `REQ-COMPAT-001` | `TC-COMPAT-001` | `fixtures/schema_meta.json` | `opensas-sas-compat/tests/compat.rs` | GREEN |
| `REQ-COMPAT-002` | `TC-COMPAT-002`, `TC-PROP-001` | `fixtures/schema_meta.json` | `opensas-sas-compat/tests/compat.rs`, `proptests.rs` | GREEN |
| `REQ-COMPAT-003` | `TC-COMPAT-003`, `TC-PROP-002` | `fixtures/schema_meta.json` | `opensas-sas-compat/tests/compat.rs`, `proptests.rs` | GREEN |
| `REQ-COMPAT-004` | `TC-COMPAT-004` | `fixtures/stages/*/dm__dm.parquet` | `opensas-sas-compat/tests/compat.rs` | GREEN |
| `REQ-COMPAT-005` | `TC-COMPAT-005` | `fixtures/schema_meta.json` | `opensas-sas-compat/tests/compat.rs` | GREEN |
| `REQ-COMPAT-006` | `TC-COMPAT-006` | `fixtures/stages/*/dm__dm.parquet` | `opensas-sas-compat/tests/compat.rs` | GREEN |
| `REQ-COMPAT-007` | `TC-COMPAT-007`, `TC-PROP-003` | `trace/formats/armcd.parquet` | `opensas-sas-compat/tests/compat.rs`, `proptests.rs` | GREEN |
| `REQ-COMPAT-008` | `TC-COMPAT-008` | `fixtures/schema_meta.json` | `opensas-sas-compat/tests/compat.rs` | GREEN |
| `REQ-COMPAT-009` | `TC-COMPAT-009` | `fixtures/stages/*/sql_bestfmt__sql_bestfmt.parquet` | `opensas-sas-compat/tests/compat.rs` | GREEN |
| `REQ-SQL-001` | `TC-STAGE-001`, `TC-E2E-001..003` | `fixtures/stages/*/csv_numsort__sorted.parquet` | `conformance-tests/tests/stage_sql.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-SQL-002` | `TC-STAGE-002`, `TC-E2E-001..003` | `fixtures/stages/*/libname_dir__te.parquet` | `conformance-tests/tests/stage_sql.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-SQL-003` | `TC-STAGE-003`, `TC-E2E-001..003` | `fixtures/stages/*/proc_datasets__proc_datasets.parquet` | `conformance-tests/tests/stage_sql.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-SQL-004` | `TC-STAGE-004`, `TC-E2E-001..003` | `fixtures/stages/*/sas7bdat_read__te.parquet` | `conformance-tests/tests/stage_sql.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-SQL-005` | `TC-STAGE-005`, `TC-E2E-001..003` | `fixtures/stages/*/sql_bestfmt__sql_bestfmt.parquet` | `conformance-tests/tests/stage_sql.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-SQL-006` | `TC-STAGE-006`, `TC-E2E-001..003` | `fixtures/stages/*/sql_ordercase__sql_ordercase.parquet` | `conformance-tests/tests/stage_sql.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-SQL-007` | `TC-STAGE-007`, `TC-E2E-001..003` | `fixtures/stages/*/xport_read__te.parquet` | `conformance-tests/tests/stage_sql.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-STEP-001` | `TC-STAGE-008`, `TC-E2E-001..003` | `fixtures/stages/*/dm__dm.parquet` | `conformance-tests/tests/stage_steps.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-STEP-002` | `TC-STAGE-009`, `TC-E2E-001..003` | `fixtures/stages/*/infile_file__people.parquet` | `conformance-tests/tests/stage_steps.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-STEP-003` | `TC-STAGE-010`, `TC-E2E-001..003` | `fixtures/stages/*/errgate_diskkeep__survivor.parquet` | `conformance-tests/tests/stage_steps.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-STEP-004` | `TC-STAGE-011`, `TC-E2E-001..003` | `fixtures/stages/*/errgate_notreplaced__*.parquet` | `conformance-tests/tests/stage_steps.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-STEP-005` | `TC-STAGE-012`, `TC-E2E-001..003` | `fixtures/stages/*/errgate_stoppedschema__*.parquet` | `conformance-tests/tests/stage_steps.rs`, `e2e_pipeline.rs` | GREEN |
| `REQ-CLI-001..004` | `TC-E2E-001`, `TC-E2E-002`, `TC-E2E-003` | `fixtures/stages/<scenario>/*.parquet` | `conformance-tests/tests/e2e_pipeline.rs` | GREEN |
