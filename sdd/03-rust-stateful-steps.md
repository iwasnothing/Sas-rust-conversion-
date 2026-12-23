# 03 — Rust Stateful Streaming Steps (`opensas-steps`)

## Scope & Traceability

- **Crate:** `rust/crates/opensas-steps`
- **Source traces:** `trace/instrumented/dm/program.sas`, `trace/instrumented/infile_file/program.sas`, `trace/instrumented/errgate_*/program.sas`, `trace/normal/exec_trace.jsonl`

## Behavioral Requirements

- **REQ-STEP-001 (`dm_derive`)**: Stream rows from `dm__subjects` in DuckDB via Arrow `RecordBatch`, derive all 21 SDTM DM columns (`STUDYID`, `DOMAIN`, `USUBJID`, `SUBJID`, `RFSTDTC`, `RFENDTC`, `RFXSTDTC`, `RFXENDTC`, `RFICDTC`, `SITEID`, `BRTHDTC`, `AGE`, `AGEU`, `SEX`, `RACE`, `ETHNIC`, `ARMCD`, `ARM`, `ACTARMCD`, `ACTARM`, `COUNTRY`) plus `_sas_row_id`:
  - `STUDYID = "DEMO-001"`, `DOMAIN = "DM"`, `SUBJID = PATNO`, `SITEID = CENTER`, `USUBJID = sas_catx("-", &[STUDYID, SITEID, SUBJID])`.
  - Dates (`FIRSTDOSE`, `LASTDOSE`, `CONSENT`, `DOB`): when non-empty, validate via `parse_yymmdd10` and re-format via `format_yymmdd10`; when empty, emit `""`. `RFXSTDTC = RFSTDTC`, `RFXENDTC = RFENDTC`.
  - When both `DOB` and `FIRSTDOSE` are non-empty: `AGE = floor(sas_yrdif_act_act(dob, firstdose))`, `AGEU = "YEARS"`; otherwise `AGE = None` (`NULL`), `AGEU = ""`.
  - `SEX`, `RACE`, `ETHNIC`, `COUNTRY`, `ARMCD`: `upcase(strip(...))`.
  - `ARM`: resolved via `FormatCatalog` (`$ARMCD` loaded from `formats/armcd.parquet`); `ACTARMCD = ARMCD`, `ACTARM = ARM`.
  - Fixture: `fixtures/stages/<scenario>/dm__dm.parquet`
- **REQ-STEP-002 (`infile_roundtrip`)**: Stream rows from `infile_file__people` (`_sas_row_id`, `name`, `age`), format each line via `sas_catx(",", &[name, age_str])` and parse/emit back into `infile_file__people` output table preserving exact row order and schema.
  - Fixture: `fixtures/stages/<scenario>/infile_file__people.parquet`
- **REQ-STEP-003 (`errgate_diskkeep`)**: Materialize `survivor` (`(1,"aa",10), (2,"bb",20), (3,"cc",30)`), simulate the compile-time stopped `DATA target.survivor` gate, verify existing `survivor` is NOT replaced, and record the gate warning.
  - Fixture: `fixtures/stages/<scenario>/errgate_diskkeep__survivor.parquet`
- **REQ-STEP-004 (`errgate_notreplaced`)**: Materialize `keeper` (`(1,"aa",10), (2,"bb",20), (3,"cc",30)`), simulate the compile-time stopped multi-output `DATA target.fresh target.keeper` gate: preserve existing `keeper` untouched and emit 0-row `fresh(_sas_row_id, fa, fb)`.
  - Fixtures: `fixtures/stages/<scenario>/errgate_notreplaced__keeper.parquet`, `errgate_notreplaced__fresh.parquet`
- **REQ-STEP-005 (`errgate_stoppedschema`)**: Materialize `keeper(k=7)`, simulate all 13 compile-time stopped steps (`c1`–`c13`, including `c3a`/`c3b`), preserving `keeper` untouched (ignoring `drop=k` on the stopped step) and emitting all 14 zero-row tables with exact compile-time column names and order.
  - Fixtures: `fixtures/stages/<scenario>/errgate_stoppedschema__*.parquet` (15 tables)
