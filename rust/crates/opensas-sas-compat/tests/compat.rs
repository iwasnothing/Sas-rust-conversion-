use std::cmp::Ordering;
use std::path::Path;

use duckdb::Connection;
use opensas_sas_compat::{
    format_best12, format_yymmdd10, parse_yymmdd10, sas_catx, sas_cmp_f64, sas_round, sas_str_eq,
    sas_upcase_strip, sas_yrdif_act_act, FormatCatalog, SasMissing,
};

#[test]
fn tc_compat_001_missing_less_than_neg_inf() {
    assert_eq!(sas_cmp_f64(None, Some(f64::NEG_INFINITY)), Ordering::Less);
    assert_eq!(sas_cmp_f64(Some(f64::NAN), Some(-1e300)), Ordering::Less);
    assert_eq!(sas_cmp_f64(None, None), Ordering::Equal);
    assert_eq!(sas_cmp_f64(Some(1.0), Some(2.0)), Ordering::Less);
}

#[test]
fn tc_compat_002_sas_round_half_away_from_zero() {
    assert_eq!(sas_round(2.5, 1.0), 3.0);
    assert_eq!(sas_round(3.5, 1.0), 4.0);
    assert_eq!(sas_round(-2.5, 1.0), -3.0);
    assert_eq!(sas_round(103.65, 0.1), 103.7);
}

#[test]
fn tc_compat_003_sas_1960_epoch_dates() {
    assert_eq!(parse_yymmdd10("1960-01-01").unwrap(), 0);
    assert_eq!(format_yymmdd10(0), "1960-01-01");
    assert_eq!(parse_yymmdd10("1959-12-31").unwrap(), -1);
    assert_eq!(format_yymmdd10(-1), "1959-12-31");
    assert!(parse_yymmdd10("2023-02-29").is_err());
    assert!(parse_yymmdd10("2024-02-29").is_ok());
}

#[test]
fn tc_compat_004_yrdif_act_act_dm_cases() {
    let cases = [
        ("1968-11-02", "2022-03-01", 53.0),
        ("1984-04-27", "2022-03-08", 37.0),
        ("1991-07-13", "2022-06-13", 30.0),
        ("1960-01-01", "2024-02-29", 64.0),
        ("2000-02-29", "2024-02-28", 23.0),
        ("1980-06-15", "2024-06-15", 44.0),
    ];
    for (dob, firstdose, expected_age) in cases {
        let d1 = parse_yymmdd10(dob).unwrap();
        let d2 = parse_yymmdd10(firstdose).unwrap();
        let age = sas_yrdif_act_act(d1, d2).floor();
        assert_eq!(age, expected_age, "failed for {dob} -> {firstdose}");
    }
}

#[test]
fn tc_compat_005_trailing_space_string_equality() {
    assert!(sas_str_eq("PBO   ", "PBO"));
    assert!(!sas_str_eq(" PBO", "PBO"));
    assert_eq!(sas_upcase_strip(" pbo "), "PBO");
}

#[test]
fn tc_compat_006_catx_joins_non_empty() {
    assert_eq!(
        sas_catx("-", &["DEMO-001", " NL01 ", "", "A101"]),
        "DEMO-001-NL01-A101"
    );
}

#[test]
fn tc_compat_007_format_catalog_parquet_lookup() {
    let conn = Connection::open_in_memory().unwrap();
    let fmt_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../trace/formats/armcd.parquet");
    let cat = FormatCatalog::load_parquet(&conn, &fmt_path).unwrap();
    assert_eq!(cat.lookup("$ARMCD", "PBO"), "Placebo");
    assert_eq!(cat.lookup("$ARMCD", "ACT "), "Active 10 mg");
    assert_eq!(cat.lookup("$ARMCD", "UNK"), "");
}

#[test]
fn tc_compat_008_special_missing_ordering() {
    assert!(SasMissing::Underscore < SasMissing::Standard);
    assert!(SasMissing::Standard < SasMissing::Letter(b'A'));
    assert!(SasMissing::Letter(b'A') < SasMissing::Letter(b'Z'));
}

#[test]
fn tc_compat_009_best12_formatting() {
    assert_eq!(format_best12(5.5), "5.5");
    assert_eq!(format_best12(7.0), "7");
    assert_eq!(format_best12(f64::NAN), ".");
}
