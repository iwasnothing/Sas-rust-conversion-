# End-to-End Binary Test Cases (`conformance-tests/tests/e2e_pipeline.rs`)

Each `TC-E2E-*` case spawns the real compiled `opensas-app` binary in an isolated temp directory with `--input-dir`, `--output-dir`, `--formats-dir`, `--dump-stages`, `--temp-dir`, and `--memory-limit 512MB`, with **zero internal mocks**, then runs `parquet_diff` against every golden stage Parquet file under `fixtures/stages/<scenario>/`.

| Test ID | Scenario | Input Dir | Golden Stages Dir | Tolerances | Expected Exit Code |
| :--- | :--- | :--- | :--- | :--- | ---: |
| `TC-E2E-001` | `normal` | `fixtures/inputs/normal` | `fixtures/stages/normal` (27 tables) | `atol=1e-9, rtol=1e-9` | `0` |
| `TC-E2E-002` | `edge_nulls_dups` | `fixtures/inputs/edge_nulls_dups` | `fixtures/stages/edge_nulls_dups` (27 tables) | `atol=1e-9, rtol=1e-9` | `0` |
| `TC-E2E-003` | `empty_partition` | `fixtures/inputs/empty_partition` | `fixtures/stages/empty_partition` (26 tables) | `atol=1e-9, rtol=1e-9` | `0` |
