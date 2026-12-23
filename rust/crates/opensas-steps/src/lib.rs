pub mod corpus_sql;
pub mod sql_stages;
pub mod stateful_steps;

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use duckdb::Connection;
use opensas_sas_compat::FormatCatalog;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct TableMetric {
    pub table: String,
    pub nobs: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StepReport {
    pub step_id: String,
    pub kind: &'static str,
    pub outputs: Vec<TableMetric>,
    pub warnings: Vec<String>,
    pub elapsed_ms: u128,
}

pub fn escape_sql_path(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

pub fn load_input_parquet(conn: &Connection, table_name: &str, path: &Path) -> Result<()> {
    let p = escape_sql_path(path);
    let sql = format!("CREATE OR REPLACE TABLE {table_name} AS SELECT * FROM read_parquet('{p}')");
    conn.execute_batch(&sql).with_context(|| {
        format!(
            "failed to load input parquet {} into {table_name}",
            path.display()
        )
    })
}

pub fn export_table_parquet(conn: &Connection, table_name: &str, path: &Path) -> Result<i64> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let p = escape_sql_path(path);
    let sql = format!("COPY {table_name} TO '{p}' (FORMAT PARQUET)");
    conn.execute_batch(&sql)
        .with_context(|| format!("failed to export {table_name} to {}", path.display()))?;
    table_row_count(conn, table_name)
}

pub fn table_row_count(conn: &Connection, table_name: &str) -> Result<i64> {
    let sql = format!("SELECT COUNT(*)::BIGINT FROM {table_name}");
    let count: i64 = conn.query_row(&sql, [], |r| r.get(0))?;
    Ok(count)
}

/// All 12 migrated SAS pipeline stage IDs in topological execution order.
pub const ALL_STAGES: &[&str] = &[
    "csv_numsort",
    "libname_dir",
    "proc_datasets",
    "sas7bdat_read",
    "sql_bestfmt",
    "sql_ordercase",
    "xport_read",
    "dm",
    "infile_file",
    "errgate_diskkeep",
    "errgate_notreplaced",
    "errgate_stoppedschema",
];

/// Execute a single stage by ID, loading its input Parquet tables from `input_dir`
/// and returning its `StepReport`.
pub fn run_stage(
    conn: &Connection,
    stage_id: &str,
    input_dir: &Path,
    formats: &FormatCatalog,
) -> Result<StepReport> {
    let t0 = Instant::now();
    let (kind, output_tables, warnings) = match stage_id {
        "csv_numsort" => {
            load_input_parquet(
                conn,
                "csv_numsort__nums",
                &input_dir.join("csv_numsort__nums.parquet"),
            )?;
            sql_stages::run_csv_numsort(conn)?;
            (
                "duckdb_sql",
                vec!["csv_numsort__sorted".to_string()],
                vec![],
            )
        }
        "libname_dir" => {
            load_input_parquet(
                conn,
                "libname_dir__te_in",
                &input_dir.join("libname_dir__te.parquet"),
            )?;
            sql_stages::run_libname_dir(conn)?;
            ("duckdb_sql", vec!["libname_dir__te".to_string()], vec![])
        }
        "proc_datasets" => {
            load_input_parquet(
                conn,
                "proc_datasets__base",
                &input_dir.join("proc_datasets__base.parquet"),
            )?;
            load_input_parquet(
                conn,
                "proc_datasets__extra",
                &input_dir.join("proc_datasets__extra.parquet"),
            )?;
            load_input_parquet(
                conn,
                "proc_datasets__tmp",
                &input_dir.join("proc_datasets__tmp.parquet"),
            )?;
            sql_stages::run_proc_datasets(conn)?;
            (
                "duckdb_sql",
                vec!["proc_datasets__proc_datasets".to_string()],
                vec![],
            )
        }
        "sas7bdat_read" => {
            load_input_parquet(
                conn,
                "sas7bdat_read__te_in",
                &input_dir.join("sas7bdat_read__te.parquet"),
            )?;
            sql_stages::run_sas7bdat_read(conn)?;
            ("duckdb_sql", vec!["sas7bdat_read__te".to_string()], vec![])
        }
        "sql_bestfmt" => {
            load_input_parquet(
                conn,
                "sql_bestfmt__d",
                &input_dir.join("sql_bestfmt__d.parquet"),
            )?;
            sql_stages::run_sql_bestfmt(conn)?;
            (
                "duckdb_sql",
                vec!["sql_bestfmt__sql_bestfmt".to_string()],
                vec![],
            )
        }
        "sql_ordercase" => {
            load_input_parquet(
                conn,
                "sql_ordercase__d",
                &input_dir.join("sql_ordercase__d.parquet"),
            )?;
            sql_stages::run_sql_ordercase(conn)?;
            (
                "duckdb_sql",
                vec!["sql_ordercase__sql_ordercase".to_string()],
                vec![],
            )
        }
        "xport_read" => {
            load_input_parquet(
                conn,
                "xport_read__te_in",
                &input_dir.join("xport_read__te.parquet"),
            )?;
            sql_stages::run_xport_read(conn)?;
            ("duckdb_sql", vec!["xport_read__te".to_string()], vec![])
        }
        "dm" => {
            load_input_parquet(
                conn,
                "dm__subjects",
                &input_dir.join("dm__subjects.parquet"),
            )?;
            stateful_steps::run_dm_derive(conn, formats)?;
            ("rust_stateful_step", vec!["dm__dm".to_string()], vec![])
        }
        "infile_file" => {
            load_input_parquet(
                conn,
                "infile_file__people_in",
                &input_dir.join("infile_file__people.parquet"),
            )?;
            stateful_steps::run_infile_roundtrip(conn)?;
            (
                "rust_stateful_step",
                vec!["infile_file__people".to_string()],
                vec![],
            )
        }
        "errgate_diskkeep" => {
            let w = stateful_steps::run_errgate_diskkeep(conn)?;
            (
                "rust_stateful_step",
                vec!["errgate_diskkeep__survivor".to_string()],
                w,
            )
        }
        "errgate_notreplaced" => {
            let w = stateful_steps::run_errgate_notreplaced(conn)?;
            (
                "rust_stateful_step",
                vec![
                    "errgate_notreplaced__keeper".to_string(),
                    "errgate_notreplaced__fresh".to_string(),
                ],
                w,
            )
        }
        "errgate_stoppedschema" => {
            let (tables, w) = stateful_steps::run_errgate_stoppedschema(conn)?;
            ("rust_stateful_step", tables, w)
        }
        other => anyhow::bail!("unknown stage_id: {other}"),
    };

    let mut outputs = Vec::with_capacity(output_tables.len());
    for tbl in output_tables {
        let nobs = table_row_count(conn, &tbl)?;
        outputs.push(TableMetric { table: tbl, nobs });
    }

    Ok(StepReport {
        step_id: stage_id.to_string(),
        kind,
        outputs,
        warnings,
        elapsed_ms: t0.elapsed().as_millis(),
    })
}
