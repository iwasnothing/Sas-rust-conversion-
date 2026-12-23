use std::path::PathBuf;

use conformance_tests::parquet_diff::{assert_parquet_eq, DiffTolerance};
use duckdb::Connection;
use opensas_sas_compat::FormatCatalog;
use opensas_steps::{export_table_parquet, run_stage};
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn verify_rust_step_across_scenarios(stage_id: &str) {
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
                .unwrap_or_else(|e| panic!("step={stage_id} scenario={scenario} failed: {e}"));
        }
    }
}

#[test]
fn tc_stage_008_dm_derive() {
    verify_rust_step_across_scenarios("dm");
}

#[test]
fn tc_stage_009_infile_roundtrip() {
    verify_rust_step_across_scenarios("infile_file");
}

#[test]
fn tc_stage_010_errgate_diskkeep() {
    verify_rust_step_across_scenarios("errgate_diskkeep");
}

#[test]
fn tc_stage_011_errgate_notreplaced() {
    verify_rust_step_across_scenarios("errgate_notreplaced");
}

#[test]
fn tc_stage_012_errgate_stoppedschema() {
    verify_rust_step_across_scenarios("errgate_stoppedschema");
}
