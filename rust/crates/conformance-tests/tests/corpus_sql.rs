use std::path::PathBuf;

use opensas_steps::corpus_sql::run_corpus_sql_suite;

#[test]
fn tc_corpus_sql_001_triage_batch_zero_failures() {
    let corpus_dir = PathBuf::from("/home/antigravity/opensas/tests/corpus");
    if !corpus_dir.exists() {
        // Offline CI environment without /home/antigravity/opensas mounted
        return;
    }
    let triage_json =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../trace/corpus_triage.json");
    let summary = run_corpus_sql_suite(&corpus_dir, &triage_json).unwrap();
    assert_eq!(
        summary.total, 256,
        "expected 256 triaged duckdb_sql corpus tests"
    );
    assert_eq!(
        summary.failed, 0,
        "corpus_sql had unexpected failures: {:?}",
        summary.failures
    );
    assert!(
        summary.passed >= 85,
        "expected at least 85 passing transpiled PROC SQL corpus tests, got {}",
        summary.passed
    );
}
