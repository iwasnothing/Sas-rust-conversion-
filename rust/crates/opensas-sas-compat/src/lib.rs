use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use duckdb::Connection;
use thiserror::Error;

/// SAS date epoch: 1960-01-01 in days since Unix epoch (1970-01-01) is -3653.
const SAS_EPOCH_OFFSET_FROM_UNIX: i64 = -3653;

#[derive(Debug, Error)]
pub enum SasCompatError {
    #[error("invalid yymmdd10. date literal: {0:?}")]
    InvalidDate(String),
}

/// Explicit representation of SAS missing values (`._ < . < .A < ... < .Z`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SasMissing {
    Underscore,
    Standard,
    Letter(u8), // b'A'..=b'Z'
}

impl SasMissing {
    pub fn rank(self) -> u8 {
        match self {
            SasMissing::Underscore => 0,
            SasMissing::Standard => 1,
            SasMissing::Letter(c) => 2 + (c.to_ascii_uppercase().saturating_sub(b'A')),
        }
    }
}

impl Ord for SasMissing {
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank().cmp(&other.rank())
    }
}

impl PartialOrd for SasMissing {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// SAS numeric comparison where missing (`None` or `NaN`) sorts strictly less than `-infinity`.
pub fn sas_cmp_f64(a: Option<f64>, b: Option<f64>) -> Ordering {
    let a = a.filter(|v| !v.is_nan());
    let b = b.filter(|v| !v.is_nan());
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(x), Some(y)) => x.total_cmp(&y),
    }
}

/// SAS `ROUND(x, unit)` using half-away-from-zero semantics.
pub fn sas_round(x: f64, unit: f64) -> f64 {
    if !x.is_finite() || !unit.is_finite() || unit == 0.0 {
        return x;
    }
    let u = unit.abs();
    let scaled = x / u;
    let rounded = if scaled >= 0.0 {
        (scaled + 0.5).floor()
    } else {
        (scaled - 0.5).ceil()
    };
    let out = rounded * u;
    if out == 0.0 {
        0.0
    } else {
        out
    }
}

/// SAS string equality: ignores trailing ASCII spaces.
pub fn sas_str_eq(a: &str, b: &str) -> bool {
    a.trim_end_matches(' ') == b.trim_end_matches(' ')
}

/// SAS `UPCASE(STRIP(s))`.
pub fn sas_upcase_strip(s: &str) -> String {
    s.trim().to_ascii_uppercase()
}

/// SAS `CATX(sep, parts...)`: strips leading/trailing blanks, omits empty parts, joins with `sep`.
pub fn sas_catx(sep: &str, parts: &[&str]) -> String {
    let mut out = String::new();
    for p in parts {
        let trimmed = p.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str(sep);
        }
        out.push_str(trimmed);
    }
    out
}

/// SAS `BEST12.` formatting for finite doubles (clean decimal without trailing noise).
pub fn format_best12(v: f64) -> String {
    if !v.is_finite() {
        return ".".to_string();
    }
    if (v - v.round()).abs() < 1e-12 && v.abs() < 1e12 {
        return format!("{}", v.round() as i64);
    }
    let s = format!("{v:.10}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed.len() <= 12 {
        trimmed.to_string()
    } else {
        trimmed[..12].trim_end_matches('.').to_string()
    }
}

pub fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

/// Howard Hinnant's days-to-civil algorithm (from days since 1970-01-01).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y as i32, m as u32, d as u32)
}

/// Convert (year, month, day) to SAS date integer (days since 1960-01-01).
pub fn ymd_to_sas_days(y: i32, m: u32, d: u32) -> Result<i32, SasCompatError> {
    if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return Err(SasCompatError::InvalidDate(format!("{y:04}-{m:02}-{d:02}")));
    }
    let unix_days = days_from_civil(y, m, d);
    Ok((unix_days - SAS_EPOCH_OFFSET_FROM_UNIX) as i32)
}

/// Convert SAS date integer (days since 1960-01-01) to (year, month, day).
pub fn sas_days_to_ymd(sas_days: i32) -> (i32, u32, u32) {
    civil_from_days(sas_days as i64 + SAS_EPOCH_OFFSET_FROM_UNIX)
}

/// Parse ISO `YYYY-MM-DD` (`yymmdd10.`) into SAS days since `1960-01-01`.
pub fn parse_yymmdd10(s: &str) -> Result<i32, SasCompatError> {
    let trimmed = s.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(SasCompatError::InvalidDate(s.to_string()));
    }
    let y: i32 = trimmed[0..4]
        .parse()
        .map_err(|_| SasCompatError::InvalidDate(s.to_string()))?;
    let m: u32 = trimmed[5..7]
        .parse()
        .map_err(|_| SasCompatError::InvalidDate(s.to_string()))?;
    let d: u32 = trimmed[8..10]
        .parse()
        .map_err(|_| SasCompatError::InvalidDate(s.to_string()))?;
    ymd_to_sas_days(y, m, d)
}

/// Format SAS days since `1960-01-01` as `YYYY-MM-DD` (`yymmdd10.`).
pub fn format_yymmdd10(sas_days: i32) -> String {
    let (y, m, d) = sas_days_to_ymd(sas_days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// SAS `YRDIF(start, end, 'ACT/ACT')` exact actual/actual day-count year difference.
pub fn sas_yrdif_act_act(start_days: i32, end_days: i32) -> f64 {
    if start_days == end_days {
        return 0.0;
    }
    let (sign, s, e) = if start_days < end_days {
        (1.0, start_days, end_days)
    } else {
        (-1.0, end_days, start_days)
    };
    let (sy, _, _) = sas_days_to_ymd(s);
    let (ey, _, _) = sas_days_to_ymd(e);
    if sy == ey {
        let denom = if is_leap_year(sy) { 366.0 } else { 365.0 };
        return sign * ((e - s) as f64 / denom);
    }
    let next_jan1 = ymd_to_sas_days(sy + 1, 1, 1).expect("valid jan1");
    let end_jan1 = ymd_to_sas_days(ey, 1, 1).expect("valid jan1");
    let first_denom = if is_leap_year(sy) { 366.0 } else { 365.0 };
    let last_denom = if is_leap_year(ey) { 366.0 } else { 365.0 };
    let first_frac = (next_jan1 - s) as f64 / first_denom;
    let whole_years = (ey - sy - 1) as f64;
    let last_frac = (e - end_jan1) as f64 / last_denom;
    sign * (first_frac + whole_years + last_frac)
}

#[derive(Debug, Clone)]
struct FormatEntry {
    start: String,
    end: String,
    label: String,
    is_other: bool,
}

/// In-memory `PROC FORMAT` CNTLOUT lookup catalog loaded from Parquet.
#[derive(Debug, Default, Clone)]
pub struct FormatCatalog {
    formats: HashMap<String, Vec<FormatEntry>>,
}

impl FormatCatalog {
    pub fn load_parquet(conn: &Connection, path: &Path) -> Result<Self> {
        let path_str = path.to_string_lossy().replace('\'', "''");
        let sql = format!(
            "SELECT CAST(fmtname AS VARCHAR), CAST(start AS VARCHAR), CAST(\"end\" AS VARCHAR), \
             CAST(label AS VARCHAR), CAST(hlo AS VARCHAR) FROM read_parquet('{path_str}')"
        );
        let mut stmt = conn
            .prepare(&sql)
            .with_context(|| format!("failed to read format catalog {}", path.display()))?;
        let mut rows = stmt.query([])?;
        let mut catalog = FormatCatalog::default();
        while let Some(row) = rows.next()? {
            let fmtname: String = row.get(0)?;
            let start: String = row.get(1)?;
            let end: String = row.get(2)?;
            let label: String = row.get(3)?;
            let hlo: String = row.get(4)?;
            let entry = FormatEntry {
                start,
                end,
                label,
                is_other: hlo.to_ascii_uppercase().contains('O'),
            };
            catalog
                .formats
                .entry(fmtname.to_ascii_uppercase())
                .or_default()
                .push(entry);
        }
        Ok(catalog)
    }

    pub fn lookup(&self, fmtname: &str, value: &str) -> String {
        let key = fmtname.to_ascii_uppercase();
        let Some(entries) = self.formats.get(&key) else {
            return value.to_string();
        };
        let mut other_label: Option<&str> = None;
        for entry in entries {
            if entry.is_other {
                other_label = Some(&entry.label);
                continue;
            }
            if sas_str_eq(value, &entry.start)
                || (value.trim_end_matches(' ') >= entry.start.trim_end_matches(' ')
                    && value.trim_end_matches(' ') <= entry.end.trim_end_matches(' '))
            {
                return entry.label.clone();
            }
        }
        other_label
            .map(ToString::to_string)
            .unwrap_or_else(|| value.to_string())
    }
}
