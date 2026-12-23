# Graph Report - Sas-rust-conversion-  (2026-12-23)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 30 nodes · 57 edges · 4 communities (2 shown, 2 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2c93e12d`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- main
- prepare_scenario_inputs
- csv_to_parquet

## God Nodes (most connected - your core abstractions)
1. `main()` - 14 edges
2. `csv_to_parquet()` - 8 edges
3. `stat_file_to_parquet()` - 7 edges
4. `prepare_scenario_inputs()` - 6 edges
5. `git_rev()` - 4 edges
6. `write_csv()` - 4 edges
7. `instrument_sas()` - 3 edges
8. `opensas_version()` - 3 edges
9. `extract_warnings()` - 2 edges
10. `Mode 0 (capture-trace) + Mode 1 Step 1 (lineage pre-processor) for all 12…` - 1 edges

## Surprising Connections (you probably didn't know these)
- `main()` --calls--> `csv_to_parquet()`  [EXTRACTED]
  fixtures/gen_samples.py → fixtures/gen_samples.py  _Bridges community 1 → community 3_
- `main()` --calls--> `git_rev()`  [EXTRACTED]
  fixtures/gen_samples.py → fixtures/gen_samples.py  _Bridges community 1 → community 2_
- `csv_to_parquet()` --calls--> `csv`  [EXTRACTED]
  fixtures/gen_samples.py →   _Bridges community 3 → community 2_

## Import Cycles
- None detected.

## Communities (4 total, 2 thin omitted)

### Community 1 - "main"
Cohesion: 0.29
Nodes (4): extract_warnings(), instrument_sas(), main(), opensas_version()

### Community 2 - "prepare_scenario_inputs"
Cohesion: 0.33
Nodes (3): git_rev(), prepare_scenario_inputs(), write_csv()

## Knowledge Gaps
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `main()` connect `main` to `gen_samples.py`, `prepare_scenario_inputs`, `csv_to_parquet`?**
  _High betweenness centrality (0.144) - this node is a cross-community bridge._
- **Why does `csv_to_parquet()` connect `csv_to_parquet` to `gen_samples.py`, `main`, `prepare_scenario_inputs`?**
  _High betweenness centrality (0.090) - this node is a cross-community bridge._
- **Why does `stat_file_to_parquet()` connect `csv_to_parquet` to `gen_samples.py`, `main`, `prepare_scenario_inputs`?**
  _High betweenness centrality (0.085) - this node is a cross-community bridge._