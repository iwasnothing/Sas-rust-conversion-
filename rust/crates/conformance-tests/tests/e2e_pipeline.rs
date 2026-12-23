use std::path::PathBuf;
use std::process::Command;

use conformance_tests::parquet_diff::{assert_parquet_eq, DiffTolerance};
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn opensas_app_bin() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target_bin = manifest_dir.join("../../target/debug/opensas-app");
    if target_bin.exists() {
        return target_bin;
    }
    let status = Command::new("cargo")
        .args(["build", "--bin", "opensas-app"])
        .current_dir(manifest_dir.join("../.."))
        .status()
        .expect("failed to build opensas-app");
    assert!(status.success(), "cargo build --bin opensas-app failed");
    target_bin
}

fn run_e2e_scenario(scenario: &str, expected_table_count: usize) {
    let root = repo_root();
    let bin = opensas_app_bin();
    let tmp = tempdir().unwrap();
    let out_dir = tmp.path().join("out");
    let dump_dir = tmp.path().join("stages");
    let spill_dir = tmp.path().join("duckdb_spill");

    let output = Command::new(&bin)
        .arg("--input-dir")
        .arg(root.join("fixtures/inputs").join(scenario))
        .arg("--output-dir")
        .arg(&out_dir)
        .arg("--formats-dir")
        .arg(root.join("trace/formats"))
        .arg("--dump-stages")
        .arg(&dump_dir)
        .arg("--temp-dir")
        .arg(&spill_dir)
        .arg("--memory-limit")
        .arg("512MB")
        .output()
        .expect("failed to spawn opensas-app");

    assert!(
        output.status.success(),
        "opensas-app failed for scenario={scenario}:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let golden_dir = root.join("fixtures/stages").join(scenario);
    let mut checked = 0usize;
    for entry in std::fs::read_dir(&golden_dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("parquet") {
            continue;
        }
        let fname = path.file_name().unwrap();
        let actual_stage = dump_dir.join(fname);
        let actual_out = out_dir.join(fname);
        assert!(
            actual_stage.exists(),
            "missing dumped stage parquet {}",
            actual_stage.display()
        );
        assert!(
            actual_out.exists(),
            "missing final output parquet {}",
            actual_out.display()
        );
        assert_parquet_eq(&actual_stage, &path, DiffTolerance::default())
            .unwrap_or_else(|e| panic!("E2E dump mismatch ({scenario}): {e}"));
        assert_parquet_eq(&actual_out, &path, DiffTolerance::default())
            .unwrap_or_else(|e| panic!("E2E output mismatch ({scenario}): {e}"));
        checked += 1;
    }
    assert_eq!(
        checked, expected_table_count,
        "unexpected golden table count for scenario={scenario}"
    );
}

#[test]
fn tc_e2e_001_normal() {
    run_e2e_scenario("normal", 27);
}

#[test]
fn tc_e2e_002_edge_nulls_dups() {
    run_e2e_scenario("edge_nulls_dups", 27);
}

#[test]
fn tc_e2e_003_empty_partition() {
    run_e2e_scenario("empty_partition", 27);
}
