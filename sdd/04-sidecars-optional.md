# 04 — Optional Statistical Sidecars

## Scope

None of the 12 end-to-end programs in `opensas/tests/programs/` invoke proprietary statistical `PROC`s (`PROC MIXED`, `PROC PHREG`, `PROC GENMOD`, `PROC LOGISTIC`).

- **Decision:** No R or Python statistical sidecar is required for this workspace. If future upstream SAS jobs add statistical procedures, they will be routed via Parquet handoff in this slice.
