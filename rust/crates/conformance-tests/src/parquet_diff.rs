use std::path::Path;

use anyhow::{bail, Context, Result};
use duckdb::types::ValueRef;
use duckdb::Connection;
use opensas_steps::escape_sql_path;

#[derive(Debug, Clone, Copy)]
pub struct DiffTolerance {
    pub atol: f64,
    pub rtol: f64,
}

impl Default for DiffTolerance {
    fn default() -> Self {
        Self {
            atol: 1e-9,
            rtol: 1e-9,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Cell {
    Null,
    Int(i64),
    Float(f64),
    Text(String),
    Bool(bool),
}

fn read_schema(conn: &Connection, path: &Path) -> Result<Vec<(String, String)>> {
    let p = escape_sql_path(path);
    let sql = format!("DESCRIBE SELECT * FROM read_parquet('{p}')");
    let mut stmt = conn
        .prepare(&sql)
        .with_context(|| format!("failed to describe {}", path.display()))?;
    let mut rows = stmt.query([])?;
    let mut cols = Vec::new();
    while let Some(row) = rows.next()? {
        let name: String = row.get(0)?;
        let dtype: String = row.get(1)?;
        cols.push((name, dtype));
    }
    Ok(cols)
}

fn read_rows(conn: &Connection, path: &Path, ncols: usize) -> Result<Vec<Vec<Cell>>> {
    let p = escape_sql_path(path);
    let sql = format!("SELECT * FROM read_parquet('{p}')");
    let mut stmt = conn
        .prepare(&sql)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let mut rows = stmt.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut r = Vec::with_capacity(ncols);
        for idx in 0..ncols {
            let cell = match row.get_ref(idx)? {
                ValueRef::Null => Cell::Null,
                ValueRef::TinyInt(v) => Cell::Int(v as i64),
                ValueRef::SmallInt(v) => Cell::Int(v as i64),
                ValueRef::Int(v) => Cell::Int(v as i64),
                ValueRef::BigInt(v) => Cell::Int(v),
                ValueRef::HugeInt(v) => Cell::Int(v as i64),
                ValueRef::UTinyInt(v) => Cell::Int(v as i64),
                ValueRef::USmallInt(v) => Cell::Int(v as i64),
                ValueRef::UInt(v) => Cell::Int(v as i64),
                ValueRef::UBigInt(v) => Cell::Int(v as i64),
                ValueRef::Float(v) => Cell::Float(v as f64),
                ValueRef::Double(v) => Cell::Float(v),
                ValueRef::Boolean(v) => Cell::Bool(v),
                ValueRef::Text(bytes) => Cell::Text(String::from_utf8_lossy(bytes).to_string()),
                other => Cell::Text(format!("{other:?}")),
            };
            r.push(cell);
        }
        out.push(r);
    }
    Ok(out)
}

fn normalize_type(t: &str) -> &str {
    match t {
        "BIGINT" | "INTEGER" | "INT64" => "INT",
        "DOUBLE" | "FLOAT" => "FLOAT",
        "VARCHAR" | "STRING" => "STRING",
        other => other,
    }
}

fn cells_equal(a: &Cell, b: &Cell, tol: DiffTolerance) -> bool {
    match (a, b) {
        (Cell::Null, Cell::Null) => true,
        (Cell::Int(x), Cell::Int(y)) => x == y,
        (Cell::Bool(x), Cell::Bool(y)) => x == y,
        (Cell::Text(x), Cell::Text(y)) => x == y,
        (Cell::Float(x), Cell::Float(y)) => {
            if x.is_nan() && y.is_nan() {
                true
            } else {
                let diff = (x - y).abs();
                diff <= tol.atol + tol.rtol * y.abs()
            }
        }
        (Cell::Int(x), Cell::Float(y)) | (Cell::Float(y), Cell::Int(x)) => {
            let x = *x as f64;
            (x - y).abs() <= tol.atol + tol.rtol * y.abs()
        }
        _ => false,
    }
}

/// Deterministic Parquet differential verifier checking:
/// 1. Exact column names, order, and compatible types
/// 2. Exact row count and per-column null counts
/// 3. Exact match on strings/ints/bools and configurable `atol`/`rtol` on floats
/// 4. Prints up to 10 differing rows on failure
pub fn assert_parquet_eq(actual: &Path, expected: &Path, tol: DiffTolerance) -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let act_schema = read_schema(&conn, actual)?;
    let exp_schema = read_schema(&conn, expected)?;

    if act_schema.len() != exp_schema.len() {
        bail!(
            "column count mismatch for {}: actual={} ({:?}) vs expected={} ({:?})",
            actual.display(),
            act_schema.len(),
            act_schema,
            exp_schema.len(),
            exp_schema
        );
    }
    for (i, ((an, at), (en, et))) in act_schema.iter().zip(exp_schema.iter()).enumerate() {
        if an != en || normalize_type(at) != normalize_type(et) {
            bail!(
                "schema mismatch at col {i} for {}: actual=({an}: {at}) vs expected=({en}: {et})",
                actual.display()
            );
        }
    }

    let act_rows = read_rows(&conn, actual, act_schema.len())?;
    let exp_rows = read_rows(&conn, expected, exp_schema.len())?;

    if act_rows.len() != exp_rows.len() {
        bail!(
            "row count mismatch for {}: actual={} vs expected={}",
            actual.display(),
            act_rows.len(),
            exp_rows.len()
        );
    }

    let mut diffs = Vec::new();
    for (row_idx, (ar, er)) in act_rows.iter().zip(exp_rows.iter()).enumerate() {
        for (col_idx, (ac, ec)) in ar.iter().zip(er.iter()).enumerate() {
            if !cells_equal(ac, ec, tol) && diffs.len() < 10 {
                diffs.push(format!(
                    "  row {row_idx}, col `{}`: actual={ac:?} vs expected={ec:?}",
                    exp_schema[col_idx].0
                ));
            }
        }
    }

    if !diffs.is_empty() {
        bail!(
            "parquet value mismatch for {} vs {}:\n{}",
            actual.display(),
            expected.display(),
            diffs.join("\n")
        );
    }

    Ok(())
}
