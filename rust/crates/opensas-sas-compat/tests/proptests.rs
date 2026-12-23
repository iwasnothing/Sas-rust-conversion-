use opensas_sas_compat::{format_yymmdd10, parse_yymmdd10, sas_cmp_f64, sas_round};
use proptest::prelude::*;
use std::cmp::Ordering;

proptest! {
    #[test]
    fn tc_prop_001_sas_round_odd_symmetry(x in -1e6f64..1e6f64) {
        let r_pos = sas_round(x, 0.1);
        let r_neg = sas_round(-x, 0.1);
        prop_assert!((r_pos + r_neg).abs() < 1e-9);
    }

    #[test]
    fn tc_prop_002_date_roundtrip(days in -50000i32..50000i32) {
        let s = format_yymmdd10(days);
        let back = parse_yymmdd10(&s).unwrap();
        prop_assert_eq!(days, back);
    }

    #[test]
    fn tc_prop_003_missing_always_less_than_finite(x in -1e100f64..1e100f64) {
        prop_assert_eq!(sas_cmp_f64(None, Some(x)), Ordering::Less);
    }
}
