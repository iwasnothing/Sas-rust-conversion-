use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use duckdb::Connection;
use opensas_sas_compat::FormatCatalog;
use opensas_steps::{
    corpus_sql::run_corpus_sql_suite, escape_sql_path, export_table_parquet, run_stage, ALL_STAGES,
};

#[derive(Debug, Parser)]
#[command(
    name = "opensas-app",
    about = "Hybrid DuckDB SQL + Rust pipeline migrated from kirha-ai/opensas test programs"
)]
struct Cli {
    /// Directory containing scenario input Parquet files (<prog>__<table>.parquet)
    #[arg(long)]
    input_dir: Option<PathBuf>,

    /// Directory where final Parquet outputs are written
    #[arg(long)]
    output_dir: Option<PathBuf>,

    /// Directory containing PROC FORMAT CNTLOUT Parquet catalogs
    #[arg(long, default_value = "trace/formats")]
    formats_dir: PathBuf,

    /// Optional directory to dump every intermediate and final stage Parquet checkpoint
    #[arg(long)]
    dump_stages: Option<PathBuf>,

    /// Optional DuckDB out-of-core disk spill directory
    #[arg(long)]
    temp_dir: Option<PathBuf>,

    /// DuckDB memory limit (e.g. 512MB, 2GB)
    #[arg(long, default_value = "512MB")]
    memory_limit: String,

    /// Comma-separated list of stages to run, or "all"
    #[arg(long, default_value = "all")]
    stages: String,

    /// Optional path to opensas/tests/corpus to run the automated PROC SQL transpiler & verifier
    #[arg(long)]
    corpus_sql_dir: Option<PathBuf>,

    /// Path to trace/corpus_triage.json (used with --corpus-sql-dir)
    #[arg(long, default_value = "trace/corpus_triage.json")]
    corpus_triage: PathBuf,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Some(ref corpus_dir) = cli.corpus_sql_dir {
        let summary = run_corpus_sql_suite(corpus_dir, &cli.corpus_triage)?;
        println!("{}", serde_json::to_string_pretty(&summary)?);
        if summary.failed > 0 {
            anyhow::bail!("corpus_sql verification had {} failures", summary.failed);
        }
        return Ok(());
    }

    let input_dir = cli
        .input_dir
        .context("--input-dir is required when --corpus-sql-dir is not set")?;
    let output_dir = cli
        .output_dir
        .context("--output-dir is required when --corpus-sql-dir is not set")?;

    std::fs::create_dir_all(&output_dir)
        .with_context(|| format!("failed to create output_dir {}", output_dir.display()))?;
    if let Some(ref dump) = cli.dump_stages {
        std::fs::create_dir_all(dump)
            .with_context(|| format!("failed to create dump_stages {}", dump.display()))?;
    }

    let conn = Connection::open_in_memory().context("failed to open bundled DuckDB")?;
    let mem_limit = cli.memory_limit.replace('\'', "''");
    conn.execute_batch(&format!("SET memory_limit = '{mem_limit}';"))?;
    if let Some(ref temp_dir) = cli.temp_dir {
        std::fs::create_dir_all(temp_dir)?;
        let td = escape_sql_path(temp_dir);
        conn.execute_batch(&format!("SET temp_directory = '{td}';"))?;
    }

    let armcd_fmt = cli.formats_dir.join("armcd.parquet");
    let formats = FormatCatalog::load_parquet(&conn, &armcd_fmt)
        .with_context(|| format!("failed to load format catalog from {}", armcd_fmt.display()))?;

    let selected: Vec<&str> = if cli.stages.eq_ignore_ascii_case("all") {
        ALL_STAGES.to_vec()
    } else {
        cli.stages
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    };

    for stage_id in selected {
        let report = run_stage(&conn, stage_id, &input_dir, &formats)
            .with_context(|| format!("stage `{stage_id}` failed"))?;

        for metric in &report.outputs {
            let file_name = format!("{}.parquet", metric.table);
            export_table_parquet(&conn, &metric.table, &output_dir.join(&file_name))?;
            if let Some(ref dump_dir) = cli.dump_stages {
                export_table_parquet(&conn, &metric.table, &dump_dir.join(&file_name))?;
            }
        }

        eprintln!("{}", serde_json::to_string(&report)?);
    }

    Ok(())
}
