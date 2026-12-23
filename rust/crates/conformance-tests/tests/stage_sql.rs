use std::path::PathBuf;

use conformance_tests::parquet_diff::{assert_parquet_eq, DiffTolerance};
use duckdb::Connection;
use opensas_sas_compat::FormatCatalog;
use opensas_steps::{export_table_parquet, run_stage};
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn verify_sql_stage_across_scenarios(stage_id: &str) {
    let root = repo_root();
    let formats_path = root.join("trace/formats/armcd.parquet");
    for scenario in ["normal", "edge_nulls_dups", "empty_partition"] {
        let conn = Connection::open_in_memory().unwrap();
        let formats = FormatCatalog::load_parquet(&conn, &formats_path).unwrap();
        let in_dir = root.join("fixtures/inputs").join(scenario);
        let stage_dir = root.join("fixtures/stages").join(scenario);
        let tmp = tempdir().unwrap();

        let report = run_stage(&conn, stage_id, &in_dir, &formats).unwrap();
        assert!(!report.outputs.is_empty());
        for m in &report.outputs {
            let out_pq = tmp.path().join(format!("{}.parquet", m.table));
            export_table_parquet(&conn, &m.table, &out_pq).unwrap();
            let golden = stage_dir.join(format!("{}.parquet", m.table));
            assert_parquet_eq(&out_pq, &golden, DiffTolerance::default())
                .unwrap_or_else(|e| panic!("stage={stage_id} scenario={scenario} failed: {e}"));
        }
    }
}

#[test]
fn tc_stage_001_csv_numsort() {
    verify_sql_stage_across_scenarios("csv_numsort");
}

#[test]
fn tc_stage_002_libname_dir() {
    verify_sql_stage_across_scenarios("libname_dir");
}

#[test]
fn tc_stage_003_proc_datasets() {
    verify_sql_stage_across_scenarios("proc_datasets");
}

#[test]
fn tc_stage_004_sas7bdat_read() {
    verify_sql_stage_across_scenarios("sas7bdat_read");
}

#[test]
fn tc_stage_005_sql_bestfmt() {
    verify_sql_stage_across_scenarios("sql_bestfmt");
}

#[test]
fn tc_stage_006_sql_ordercase() {
    verify_sql_stage_across_scenarios("sql_ordercase");
}

#[test]
fn tc_stage_007_xport_read() {
    verify_sql_stage_across_scenarios("xport_read");
}
