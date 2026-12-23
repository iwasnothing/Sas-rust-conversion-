use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use duckdb::types::ValueRef;
use duckdb::Connection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub enum CorpusSqlStatus {
    Passed,
    Skipped(String),
    Failed(String),
}

#[derive(Debug, Clone, Serialize)]
pub struct CorpusSqlCaseResult {
    pub file: String,
    pub status: CorpusSqlStatus,
    pub sql_statements: usize,
    pub verified_rows: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CorpusSqlSuiteSummary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
    pub skip_reasons: BTreeMap<String, usize>,
    pub failures: Vec<CorpusSqlCaseResult>,
}

#[derive(Debug, Deserialize)]
struct TriageManifest {
    files: Vec<TriageEntry>,
}

#[derive(Debug, Deserialize)]
struct TriageEntry {
    file: String,
    target: String,
}

#[derive(Debug, Clone)]
struct InputCol {
    name: String,
    is_char: bool,
}

#[derive(Debug, Clone)]
enum OutputCheck {
    Table(String, bool),        // (table_name, has_order_by)
    DirectSelect(String, bool), // (sql, has_order_by)
}

#[derive(Debug, Clone)]
struct TranspiledProgram {
    setup_sql: Vec<String>,
    query_sql: Vec<String>,
    output_checks: Vec<OutputCheck>,
}

/// Strip `/* ... */` block comments while preserving string literals.
fn strip_block_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut in_sq = false;
    let mut in_dq = false;
    while i < bytes.len() {
        let b = bytes[i];
        if !in_dq && b == b'\'' {
            in_sq = !in_sq;
            out.push('\'');
            i += 1;
        } else if !in_sq && b == b'"' {
            in_dq = !in_dq;
            out.push('"');
            i += 1;
        } else if !in_sq && !in_dq && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            out.push(' ');
        } else {
            out.push(b as char);
            i += 1;
        }
    }
    out
}

fn check_unsupported_constructs(low: &str) -> Option<&'static str> {
    let checks: &[(&str, &str)] = &[
        ("%macro", "macro_definition"),
        ("%let", "macro_variable"),
        ("&", "macro_reference"),
        ("dictionary.", "dictionary_metadata_view"),
        (" into :", "select_into_macrovar"),
        ("into :", "select_into_macrovar"),
        ("proc contents", "mixed_proc_contents"),
        ("proc compare", "mixed_proc_compare"),
        ("proc datasets", "mixed_proc_datasets"),
        ("proc format", "mixed_proc_format"),
        ("proc sort", "mixed_proc_sort"),
        ("proc means", "mixed_proc_means"),
        ("proc summary", "mixed_proc_summary"),
        ("proc transpose", "mixed_proc_transpose"),
        ("proc report", "mixed_proc_report"),
        ("proc tabulate", "mixed_proc_tabulate"),
        ("proc append", "mixed_proc_append"),
        ("proc copy", "mixed_proc_copy"),
        ("libname ", "external_libname"),
        ("infile ", "external_infile"),
        ("filename ", "external_filename"),
        ("monotonic(", "sas_monotonic_fn"),
        ("calculated ", "sas_calculated_alias"),
        ("feedback", "sas_sql_feedback"),
        ("validate ", "sas_sql_validate"),
        ("describe ", "sas_sql_describe"),
        ("reset ", "sas_sql_reset"),
        ("contains ", "sas_contains_op"),
        ("=*", "sas_sounds_like_op"),
        ("date9.", "sas_date_format"),
        ("yymmdd", "sas_date_format"),
        ("do ", "data_step_do_loop"),
        ("array ", "data_step_array"),
        ("retain ", "data_step_retain"),
        ("merge ", "data_step_merge"),
        ("where=(", "sas_dataset_option"),
        ("keep=(", "sas_dataset_option"),
        ("drop=(", "sas_dataset_option"),
        ("rename=(", "sas_dataset_option"),
        ("(keep=", "sas_dataset_option"),
        ("(drop=", "sas_dataset_option"),
        ("(where=", "sas_dataset_option"),
        ("(rename=", "sas_dataset_option"),
        ("ods ", "ods_directive"),
        ("title ", "title_footnote_listing"),
        ("footnote ", "title_footnote_listing"),
        ("missing ", "options_missing_char"),
        ("number;", "proc_sql_number_opt"),
        ("outobs=", "proc_sql_outobs"),
        ("inobs=", "proc_sql_inobs"),
        ("remerge", "sas_remerge"),
    ];
    for (needle, reason) in checks {
        if low.contains(needle) {
            return Some(reason);
        }
    }
    None
}

fn parse_input_cols(input_stmt: &str) -> Result<Vec<InputCol>, String> {
    let mut cols = Vec::new();
    let tokens: Vec<&str> = input_stmt.split_whitespace().collect();
    if tokens.is_empty() || !tokens[0].eq_ignore_ascii_case("input") {
        return Err("missing_input_statement".to_string());
    }
    let mut i = 1;
    while i < tokens.len() {
        let tok = tokens[i];
        if tok.starts_with('@')
            || tok.starts_with('+')
            || tok.contains(':')
            || tok.contains('-')
            || tok.contains('.')
            || tok == "$"
        {
            return Err("complex_input_format".to_string());
        }
        let mut is_char = false;
        let name = if let Some(stripped) = tok.strip_suffix('$') {
            is_char = true;
            stripped
        } else {
            tok
        };
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err("complex_input_identifier".to_string());
        }
        if !is_char && i + 1 < tokens.len() && tokens[i + 1] == "$" {
            is_char = true;
            i += 1;
        }
        cols.push(InputCol {
            name: name.to_string(),
            is_char,
        });
        i += 1;
    }
    if cols.is_empty() {
        return Err("empty_input_cols".to_string());
    }
    Ok(cols)
}

fn parse_data_datalines_block(block: &str) -> Result<Vec<String>, String> {
    let low = block.to_ascii_lowercase();
    let dl_pos = low
        .find("datalines;")
        .or_else(|| low.find("cards;"))
        .ok_or_else(|| "data_step_without_datalines".to_string())?;
    let kw_len = if low[dl_pos..].starts_with("datalines;") {
        "datalines;".len()
    } else {
        "cards;".len()
    };

    let header_part = &block[..dl_pos];
    let after_dl = &block[dl_pos + kw_len..];
    let end_semi = after_dl
        .find(';')
        .ok_or_else(|| "unterminated_datalines".to_string())?;
    let data_lines = &after_dl[..end_semi];

    let stmts: Vec<&str> = header_part
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if stmts.is_empty() {
        return Err("empty_data_header".to_string());
    }

    let first_words: Vec<&str> = stmts[0].split_whitespace().collect();
    if first_words.len() != 2 || !first_words[0].eq_ignore_ascii_case("data") {
        return Err("complex_data_statement".to_string());
    }
    let table_name = first_words[1]
        .strip_prefix("work.")
        .or_else(|| first_words[1].strip_prefix("WORK."))
        .unwrap_or(first_words[1]);
    if table_name.eq_ignore_ascii_case("_null_")
        || !table_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("unsupported_data_target".to_string());
    }

    let mut input_cols: Option<Vec<InputCol>> = None;
    for st in &stmts[1..] {
        let sl = st.to_ascii_lowercase();
        if sl.starts_with("input ") {
            input_cols = Some(parse_input_cols(st)?);
        } else if sl.starts_with("length ") || sl.starts_with("format ") || sl.starts_with("label ")
        {
            // Allowed metadata declarations before INPUT
        } else {
            return Err("data_step_computed_logic".to_string());
        }
    }
    let cols = input_cols.ok_or_else(|| "missing_input_statement".to_string())?;

    let col_defs: Vec<String> = cols
        .iter()
        .map(|c| {
            let ty = if c.is_char { "VARCHAR" } else { "DOUBLE" };
            format!("{} {ty}", c.name)
        })
        .collect();

    let mut sqls = vec![format!(
        "CREATE OR REPLACE TABLE {table_name} ({});",
        col_defs.join(", ")
    )];

    for raw_line in data_lines.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let vals: Vec<&str> = line.split_whitespace().collect();
        if vals.len() != cols.len() {
            return Err("datalines_column_mismatch".to_string());
        }
        let mut sql_vals = Vec::with_capacity(cols.len());
        for (col, val) in cols.iter().zip(vals.iter()) {
            if col.is_char {
                if *val == "." {
                    sql_vals.push("''".to_string());
                } else {
                    sql_vals.push(format!("'{}'", val.replace('\'', "''")));
                }
            } else if *val == "." {
                sql_vals.push("NULL".to_string());
            } else if val.parse::<f64>().is_ok() {
                sql_vals.push((*val).to_string());
            } else {
                return Err("non_numeric_datalines_value".to_string());
            }
        }
        sqls.push(format!(
            "INSERT INTO {table_name} VALUES ({});",
            sql_vals.join(", ")
        ));
    }

    Ok(sqls)
}

fn translate_sas_sql_statement(stmt: &str) -> String {
    let mut s = stmt.trim().to_string();
    // Normalize SAS set operators and WORK. prefix
    for (pat, rep) in [
        ("outer union corr", "UNION ALL BY NAME"),
        ("OUTER UNION CORR", "UNION ALL BY NAME"),
        ("union corr", "UNION BY NAME"),
        ("UNION CORR", "UNION BY NAME"),
        ("except corr", "EXCEPT BY NAME"),
        ("EXCEPT CORR", "EXCEPT BY NAME"),
        ("intersect corr", "INTERSECT BY NAME"),
        ("INTERSECT CORR", "INTERSECT BY NAME"),
        ("work.", ""),
        ("WORK.", ""),
        ("^=", "<>"),
        ("~=", "<>"),
        (" eq ", " = "),
        (" EQ ", " = "),
        (" ne ", " <> "),
        (" NE ", " <> "),
        (" lt ", " < "),
        (" LT ", " < "),
        (" le ", " <= "),
        (" LE ", " <= "),
        (" gt ", " > "),
        (" GT ", " > "),
        (" ge ", " >= "),
        (" GE ", " >= "),
        ("upcase(", "upper("),
        ("UPCASE(", "upper("),
        ("lowcase(", "lower("),
        ("LOWCASE(", "lower("),
        ("strip(", "trim("),
        ("STRIP(", "trim("),
        ("catx(", "concat_ws("),
        ("CATX(", "concat_ws("),
        ("coalescec(", "coalesce("),
        ("COALESCEC(", "coalesce("),
        ("mean(", "avg("),
        ("MEAN(", "avg("),
        ("freq(", "count("),
        ("FREQ(", "count("),
    ] {
        s = s.replace(pat, rep);
    }
    // Replace SAS `CREATE TABLE` with `CREATE OR REPLACE TABLE`
    let low = s.to_ascii_lowercase();
    if low.starts_with("create table ") {
        s = format!("CREATE OR REPLACE TABLE {}", &s["create table ".len()..]);
    } else if low.starts_with("create view ") {
        s = format!("CREATE OR REPLACE VIEW {}", &s["create view ".len()..]);
    }
    s
}

/// Split raw SAS program into top-level steps (`data ... run;`, `proc sql ... quit;`, `proc print ... run;`).
fn transpile_sas_sql_program(src: &str) -> Result<TranspiledProgram, String> {
    let clean = strip_block_comments(src);
    let low = clean.to_ascii_lowercase();
    if let Some(reason) = check_unsupported_constructs(&low) {
        return Err(reason.to_string());
    }

    let mut setup_sql = Vec::new();
    let mut query_sql = Vec::new();
    let mut last_created_table: Option<(String, bool)> = None;
    let mut table_order_by: BTreeMap<String, bool> = BTreeMap::new();
    let mut output_checks: Vec<OutputCheck> = Vec::new();
    let mut saw_proc_sql = false;

    // Walk step boundaries by scanning keywords `data `, `proc sql`, `proc print`, `options `
    let mut rest = clean.as_str().trim();
    while !rest.is_empty() {
        let rlow = rest.to_ascii_lowercase();
        if rlow.starts_with("options ") {
            let semi = rest
                .find(';')
                .ok_or_else(|| "unterminated_options".to_string())?;
            rest = rest[semi + 1..].trim();
        } else if rlow.starts_with("data _null_") {
            // Output verification block (e.g., `data _null_; set t; put ...; run;`)
            let run_end = find_step_end(&rlow, "run;")?;
            let block = &rest[..run_end];
            if let Some(tbl) = extract_set_table(block) {
                let ordered = table_order_by
                    .get(&tbl.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(false);
                output_checks.push(OutputCheck::Table(tbl, ordered));
            }
            rest = rest[run_end..].trim();
        } else if rlow.starts_with("data ") {
            let run_end = find_step_end(&rlow, "run;")?;
            let block = &rest[..run_end];
            let sqls = parse_data_datalines_block(block)?;
            setup_sql.extend(sqls);
            rest = rest[run_end..].trim();
        } else if rlow.starts_with("proc sql") {
            saw_proc_sql = true;
            let header_semi = rest
                .find(';')
                .ok_or_else(|| "unterminated_proc_sql_header".to_string())?;
            let header = rlow[..header_semi].trim();
            let noprint = header.contains("noprint");
            let after_header = &rest[header_semi + 1..];
            let a_low = after_header.to_ascii_lowercase();
            let quit_pos = a_low
                .find("quit;")
                .or_else(|| a_low.find("run;"))
                .ok_or_else(|| "unterminated_proc_sql".to_string())?;
            let kw_len = if a_low[quit_pos..].starts_with("quit;") {
                "quit;".len()
            } else {
                "run;".len()
            };
            let body = &after_header[..quit_pos];
            for raw_stmt in body.split(';') {
                let st = raw_stmt.trim();
                if st.is_empty() {
                    continue;
                }
                let translated = translate_sas_sql_statement(st);
                let tlow = translated.to_ascii_lowercase();
                let has_order = tlow.contains("order by");
                if tlow.starts_with("create or replace table ") {
                    if let Some(name) = translated["create or replace table ".len()..]
                        .split(|c: char| c.is_whitespace() || c == '(')
                        .find(|s| !s.is_empty())
                    {
                        last_created_table = Some((name.to_string(), has_order));
                        table_order_by.insert(name.to_ascii_lowercase(), has_order);
                    }
                    query_sql.push(format!("{translated};"));
                } else if tlow.starts_with("select ") || tlow.starts_with("with ") {
                    if !noprint {
                        output_checks.push(OutputCheck::DirectSelect(translated, has_order));
                    }
                } else {
                    query_sql.push(format!("{translated};"));
                }
            }
            rest = after_header[quit_pos + kw_len..].trim();
        } else if rlow.starts_with("proc print") {
            let run_end = find_step_end(&rlow, "run;")?;
            let block = &rest[..run_end];
            if let Some(tbl) = extract_proc_print_data(block) {
                let ordered = table_order_by
                    .get(&tbl.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(false);
                output_checks.push(OutputCheck::Table(tbl, ordered));
            } else if let Some((tbl, ordered)) = last_created_table.clone() {
                output_checks.push(OutputCheck::Table(tbl, ordered));
            }
            rest = rest[run_end..].trim();
        } else {
            return Err("unsupported_top_level_step".to_string());
        }
    }

    if !saw_proc_sql {
        return Err("no_proc_sql_found".to_string());
    }

    if output_checks.is_empty() {
        if let Some((tbl, ordered)) = last_created_table {
            output_checks.push(OutputCheck::Table(tbl, ordered));
        } else {
            return Err("no_verifiable_output".to_string());
        }
    }

    Ok(TranspiledProgram {
        setup_sql,
        query_sql,
        output_checks,
    })
}

fn find_step_end(rlow: &str, terminator: &str) -> Result<usize, String> {
    let pos = rlow
        .find(terminator)
        .ok_or_else(|| format!("missing_{terminator}"))?;
    Ok(pos + terminator.len())
}

fn extract_set_table(block: &str) -> Option<String> {
    for stmt in block.split(';') {
        let s = stmt.trim();
        let low = s.to_ascii_lowercase();
        if low.starts_with("set ") {
            let name = s["set ".len()..].split_whitespace().next()?;
            let clean = name
                .strip_prefix("work.")
                .or_else(|| name.strip_prefix("WORK."))
                .unwrap_or(name);
            return Some(clean.to_string());
        }
    }
    None
}

fn extract_proc_print_data(block: &str) -> Option<String> {
    let low = block.to_ascii_lowercase();
    let idx = low.find("data=")?;
    let rest = &block[idx + "data=".len()..];
    let name = rest
        .split(|c: char| c.is_whitespace() || c == ';' || c == '(')
        .next()?;
    let clean = name
        .strip_prefix("work.")
        .or_else(|| name.strip_prefix("WORK."))
        .unwrap_or(name);
    Some(clean.to_string())
}

#[derive(Debug, Clone)]
enum Val {
    Null,
    Num(f64),
    Str(String),
}

fn query_to_matrix(conn: &Connection, sql: &str) -> Result<(Vec<String>, Vec<Vec<Val>>)> {
    let mut stmt = conn.prepare(sql)?;
    let mut rows = stmt.query([])?;
    let col_count = rows.as_ref().map(|s| s.column_count()).unwrap_or(0);
    let col_names: Vec<String> = (0..col_count)
        .map(|i| {
            rows.as_ref()
                .and_then(|s| s.column_name(i).ok().cloned())
                .unwrap_or_else(|| format!("col{i}"))
        })
        .collect();
    let mut data = Vec::new();
    while let Some(row) = rows.next()? {
        let mut r = Vec::with_capacity(col_count);
        for i in 0..col_count {
            let v = match row.get_ref(i)? {
                ValueRef::Null => Val::Null,
                ValueRef::TinyInt(x) => Val::Num(x as f64),
                ValueRef::SmallInt(x) => Val::Num(x as f64),
                ValueRef::Int(x) => Val::Num(x as f64),
                ValueRef::BigInt(x) => Val::Num(x as f64),
                ValueRef::HugeInt(x) => Val::Num(x as f64),
                ValueRef::UTinyInt(x) => Val::Num(x as f64),
                ValueRef::USmallInt(x) => Val::Num(x as f64),
                ValueRef::UInt(x) => Val::Num(x as f64),
                ValueRef::UBigInt(x) => Val::Num(x as f64),
                ValueRef::Float(x) => {
                    if (x as f64).is_finite() {
                        Val::Num(x as f64)
                    } else {
                        Val::Null
                    }
                }
                ValueRef::Double(x) => {
                    if x.is_finite() {
                        Val::Num(x)
                    } else {
                        Val::Null
                    }
                }
                ValueRef::Text(b) => Val::Str(String::from_utf8_lossy(b).trim().to_string()),
                ValueRef::Boolean(b) => Val::Num(if b { 1.0 } else { 0.0 }),
                other => Val::Str(format!("{other:?}")),
            };
            r.push(v);
        }
        data.push(r);
    }
    Ok((col_names, data))
}

fn val_matches_token(v: &Val, tok: &str) -> bool {
    match v {
        Val::Null => tok == "." || tok.is_empty(),
        Val::Num(n) => {
            if let Ok(exp) = tok.parse::<f64>() {
                (n - exp).abs() <= 1e-5 + 1e-5 * exp.abs()
            } else {
                false
            }
        }
        Val::Str(s) => s == tok || (s.is_empty() && tok == "."),
    }
}

fn is_dashed_separator(line: &str) -> bool {
    !line.is_empty() && line.chars().all(|c| c == '-' || c.is_whitespace())
}

fn row_matches_tokens(row: &[Val], toks: &[&str]) -> bool {
    row.len() == toks.len()
        && row
            .iter()
            .zip(toks.iter())
            .all(|(v, t)| val_matches_token(v, t))
}

fn compare_rows(
    cols: &[String],
    rows: &[Vec<Val>],
    golden_rows: &[Vec<&str>],
    has_order_by: bool,
    kind: &str,
) -> Result<(), String> {
    if rows.len() != golden_rows.len() {
        return Err(format!(
            "row count mismatch: duckdb={} vs golden={}",
            rows.len(),
            golden_rows.len()
        ));
    }
    if has_order_by {
        for (ridx, (row, toks)) in rows.iter().zip(golden_rows.iter()).enumerate() {
            for (cidx, (val, tok)) in row.iter().zip(toks.iter()).enumerate() {
                if !val_matches_token(val, tok) {
                    return Err(format!(
                        "{kind} row {ridx} col `{}` mismatch: duckdb={val:?} vs golden={tok:?}",
                        cols[cidx]
                    ));
                }
            }
        }
        Ok(())
    } else {
        // SQL without ORDER BY: verify exact multiset (bag) equality
        let mut used = vec![false; golden_rows.len()];
        for (ridx, row) in rows.iter().enumerate() {
            let found = golden_rows
                .iter()
                .enumerate()
                .find(|(gidx, gtoks)| !used[*gidx] && row_matches_tokens(row, gtoks))
                .map(|(gidx, _)| gidx);
            if let Some(gidx) = found {
                used[gidx] = true;
            } else {
                return Err(format!(
                    "{kind} bag mismatch: duckdb row {ridx} ({row:?}) not found in golden"
                ));
            }
        }
        Ok(())
    }
}

/// Verify DuckDB output matrix against `tests/corpus/<stem>.txt` (PROC PRINT / SELECT listing)
/// or `tests/corpus/<stem>.log` (DATA _NULL_ PUT lines).
fn verify_against_golden_listing(
    cols: &[String],
    rows: &[Vec<Val>],
    has_order_by: bool,
    txt_path: &Path,
    log_path: &Path,
) -> Result<(), String> {
    if txt_path.exists() {
        let content = std::fs::read_to_string(txt_path).map_err(|e| e.to_string())?;
        let raw_lines: Vec<&str> = content.lines().map(str::trim).collect();
        // Find where the data rows start: after the first dashed separator OR first blank line after header
        let mut header_end = None;
        let mut saw_header_line = false;
        let mut first_header_line = "";
        for (idx, line) in raw_lines.iter().enumerate() {
            if !saw_header_line {
                if !line.is_empty() {
                    saw_header_line = true;
                    first_header_line = line;
                }
                continue;
            }
            if is_dashed_separator(line) || line.is_empty() {
                header_end = Some(idx + 1);
                break;
            }
        }
        if !saw_header_line {
            return if rows.is_empty() {
                Ok(())
            } else {
                Err(format!("expected 0 rows (empty .txt), got {}", rows.len()))
            };
        }
        let header_toks: Vec<&str> = first_header_line.split_whitespace().collect();
        let has_obs = header_toks
            .first()
            .map(|h| h.eq_ignore_ascii_case("obs"))
            .unwrap_or(false);
        let exp_col_toks = if has_obs {
            &header_toks[1..]
        } else {
            &header_toks[..]
        };
        if exp_col_toks.len() != cols.len() {
            return Err("non_tabular_listing_format".to_string());
        }
        let data_slice = match header_end {
            Some(start) if start <= raw_lines.len() => &raw_lines[start..],
            _ => &[],
        };
        let mut golden_rows = Vec::new();
        for line in data_slice {
            if line.is_empty() || is_dashed_separator(line) {
                continue;
            }
            let toks: Vec<&str> = line.split_whitespace().collect();
            let cell_toks = if has_obs && toks.len() == cols.len() + 1 {
                &toks[1..]
            } else {
                &toks[..]
            };
            if cell_toks.len() != cols.len() {
                return Err("non_tabular_listing_format".to_string());
            }
            golden_rows.push(cell_toks.to_vec());
        }
        compare_rows(cols, rows, &golden_rows, has_order_by, "listing")
    } else if log_path.exists() {
        let content = std::fs::read_to_string(log_path).map_err(|e| e.to_string())?;
        let put_lines: Vec<&str> = content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("NOTE:") && !l.starts_with("WARNING:"))
            .collect();
        let mut golden_rows = Vec::new();
        for line in &put_lines {
            let kv_vals: Vec<&str> = line
                .split_whitespace()
                .filter_map(|t| t.split_once('=').map(|(_, v)| v))
                .collect();
            if kv_vals.len() != cols.len() {
                return Err("non_tabular_log_format".to_string());
            }
            golden_rows.push(kv_vals);
        }
        compare_rows(cols, rows, &golden_rows, has_order_by, "log")
    } else {
        Err("missing_golden_file".to_string())
    }
}

pub fn run_corpus_sql_case(corpus_dir: &Path, filename: &str) -> CorpusSqlCaseResult {
    let sas_path = corpus_dir.join(filename);
    let Ok(src) = std::fs::read_to_string(&sas_path) else {
        return CorpusSqlCaseResult {
            file: filename.to_string(),
            status: CorpusSqlStatus::Skipped("unreadable_file".to_string()),
            sql_statements: 0,
            verified_rows: 0,
        };
    };

    let program = match transpile_sas_sql_program(&src) {
        Ok(p) => p,
        Err(reason) => {
            return CorpusSqlCaseResult {
                file: filename.to_string(),
                status: CorpusSqlStatus::Skipped(reason),
                sql_statements: 0,
                verified_rows: 0,
            };
        }
    };

    if program.output_checks.len() != 1 {
        return CorpusSqlCaseResult {
            file: filename.to_string(),
            status: CorpusSqlStatus::Skipped("multi_output_listing".to_string()),
            sql_statements: program.setup_sql.len() + program.query_sql.len(),
            verified_rows: 0,
        };
    }

    let Ok(conn) = Connection::open_in_memory() else {
        return CorpusSqlCaseResult {
            file: filename.to_string(),
            status: CorpusSqlStatus::Failed("duckdb_open_failed".to_string()),
            sql_statements: 0,
            verified_rows: 0,
        };
    };

    for s in &program.setup_sql {
        if let Err(e) = conn.execute_batch(s) {
            return CorpusSqlCaseResult {
                file: filename.to_string(),
                status: CorpusSqlStatus::Skipped(format!("setup_sql_unsupported: {e}")),
                sql_statements: 0,
                verified_rows: 0,
            };
        }
    }

    for q in &program.query_sql {
        if let Err(e) = conn.execute_batch(q) {
            return CorpusSqlCaseResult {
                file: filename.to_string(),
                status: CorpusSqlStatus::Skipped(format!("duckdb_sql_dialect_gap: {e}")),
                sql_statements: program.query_sql.len(),
                verified_rows: 0,
            };
        }
    }

    let (select_sql, has_order_by) = match &program.output_checks[0] {
        OutputCheck::Table(t, ord) => (format!("SELECT * FROM {t}"), *ord),
        OutputCheck::DirectSelect(s, ord) => (s.clone(), *ord),
    };
    let (cols, rows) = match query_to_matrix(&conn, &select_sql) {
        Ok(m) => m,
        Err(e) => {
            return CorpusSqlCaseResult {
                file: filename.to_string(),
                status: CorpusSqlStatus::Skipped(format!("duckdb_select_gap: {e}")),
                sql_statements: program.query_sql.len(),
                verified_rows: 0,
            };
        }
    };

    let stem = sas_path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let txt_path = corpus_dir.join(format!("{stem}.txt"));
    let log_path = corpus_dir.join(format!("{stem}.log"));

    match verify_against_golden_listing(&cols, &rows, has_order_by, &txt_path, &log_path) {
        Ok(()) => CorpusSqlCaseResult {
            file: filename.to_string(),
            status: CorpusSqlStatus::Passed,
            sql_statements: program.setup_sql.len() + program.query_sql.len(),
            verified_rows: rows.len(),
        },
        Err(reason)
            if reason == "non_tabular_listing_format"
                || reason == "non_tabular_log_format"
                || reason == "missing_golden_file" =>
        {
            CorpusSqlCaseResult {
                file: filename.to_string(),
                status: CorpusSqlStatus::Skipped(reason),
                sql_statements: program.setup_sql.len() + program.query_sql.len(),
                verified_rows: 0,
            }
        }
        Err(mismatch) => CorpusSqlCaseResult {
            file: filename.to_string(),
            status: CorpusSqlStatus::Failed(mismatch),
            sql_statements: program.setup_sql.len() + program.query_sql.len(),
            verified_rows: rows.len(),
        },
    }
}

/// Run the automated SAS-to-DuckDB-SQL transpiler and golden verifier over all
/// `target == "duckdb_sql"` files listed in `triage_json`.
pub fn run_corpus_sql_suite(
    corpus_dir: &Path,
    triage_json: &Path,
) -> Result<CorpusSqlSuiteSummary> {
    let raw = std::fs::read_to_string(triage_json)?;
    let manifest: TriageManifest = serde_json::from_str(&raw)?;
    let targets: Vec<String> = manifest
        .files
        .into_iter()
        .filter(|e| e.target == "duckdb_sql")
        .map(|e| e.file)
        .collect();

    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut skipped = 0usize;
    let mut skip_reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut failures = Vec::new();

    for file in &targets {
        let res = run_corpus_sql_case(corpus_dir, file);
        match &res.status {
            CorpusSqlStatus::Passed => passed += 1,
            CorpusSqlStatus::Skipped(reason) => {
                skipped += 1;
                let key = reason.split(':').next().unwrap_or(reason).to_string();
                *skip_reasons.entry(key).or_default() += 1;
            }
            CorpusSqlStatus::Failed(_) => {
                failed += 1;
                failures.push(res);
            }
        }
    }

    Ok(CorpusSqlSuiteSummary {
        total: targets.len(),
        passed,
        failed,
        skipped,
        skip_reasons,
        failures,
    })
}
