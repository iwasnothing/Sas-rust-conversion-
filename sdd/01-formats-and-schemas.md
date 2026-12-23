# 01 — Formats, Schemas, and SAS Semantics (`opensas-sas-compat`)

## Scope & Traceability

- **Source artifacts:** `trace/contents.json`, `fixtures/schema_meta.json`, `trace/formats/armcd.parquet`, `trace/instrumented/dm/program.sas`
- **Crate:** `rust/crates/opensas-sas-compat`

## Behavioral Requirements

- **REQ-COMPAT-001**: Numeric missing value comparison MUST treat SAS missing (`None` / `NaN`) as strictly less than $-\infty$ (`sas_cmp_f64`), matching SAS `PROC SORT` and `ORDER BY` ordering.
- **REQ-COMPAT-002**: `sas_round(x, unit)` MUST implement half-away-from-zero rounding (matching SAS `ROUND()`, not IEEE-754 round-half-to-even).
- **REQ-COMPAT-003**: SAS date conversion (`parse_yymmdd10` / `format_yymmdd10` / `days_since_1960`) MUST use the `1960-01-01` epoch (day `0`), rejecting invalid calendar dates.
- **REQ-COMPAT-004**: `sas_yrdif_act_act(start_days, end_days)` MUST compute SAS `YRDIF(start, end, 'ACT/ACT')` accurately across leap years (e.g., `1968-11-02` to `2022-03-01` -> `floor = 53`, `1984-04-27` to `2022-03-08` -> `floor = 37`, `1991-07-13` to `2022-06-13` -> `floor = 30`, `1960-01-01` to `2024-02-29` -> `floor = 64`, `2000-02-29` to `2024-02-28` -> `floor = 23`).
- **REQ-COMPAT-005**: String equality (`sas_str_eq`) MUST trim trailing ASCII spaces before comparing, matching SAS fixed-width character semantics.
- **REQ-COMPAT-006**: `sas_catx(sep, parts)` MUST strip leading/trailing blanks from each part, skip empty parts, and join non-empty parts with `sep`.
- **REQ-COMPAT-007**: `FormatCatalog::load_parquet(path)` MUST load `PROC FORMAT` CNTLOUT Parquet tables (`fmtname`, `start`, `end`, `label`, `hlo`) and resolve exact/range/`OTHER` (`hlo == "O"`) lookups (used by `dm` for `$ARMCD`: `"PBO" -> "Placebo"`, `"ACT" -> "Active 10 mg"`, `OTHER -> ""`).
- **REQ-COMPAT-008**: Special missing values (`.A`–`.Z`, `._`) MUST be representable via `SasMissing` enum and ordered `._ < . < .A < ... < .Z < -inf`.
- **REQ-COMPAT-009**: Numeric formatting (`format_best12`) MUST format finite floats within 12-character SAS `BEST12.` precision (`atol = 1e-9`, `rtol = 1e-9`).

## SAS Semantic Traps Checklist

- `.` (missing) `< -inf` in sorts and comparisons (`NULLS FIRST` in DuckDB SQL).
- `1960-01-01` epoch for SAS dates (negative integers for pre-1960 dates).
- Trailing-space trimming in string comparisons and `strip()` / `upcase()`.
- `YRDIF(..., 'ACT/ACT')` leap-year fractional year calculation (not `days / 365.25`).
- `_sas_row_id` synthetic `int64` column preserved on all input/stage Parquet tables for deterministic row-order verification.

## Fixture Mapping

- `trace/formats/armcd.parquet` -> `REQ-COMPAT-007`
- `fixtures/schema_meta.json` -> `REQ-COMPAT-001`..`REQ-COMPAT-009`
