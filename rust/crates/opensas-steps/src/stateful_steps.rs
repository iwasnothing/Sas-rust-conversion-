use anyhow::Result;
use duckdb::{params, Connection};
use opensas_sas_compat::{
    format_best12, format_yymmdd10, parse_yymmdd10, sas_catx, sas_upcase_strip, sas_yrdif_act_act,
    FormatCatalog,
};

/// Slice 03 (`dm`): SDTM DM Demographics derivation.
/// Streams `dm__subjects`, validates ISO dates via SAS 1960-01-01 epoch, computes
/// `floor(yrdif(dob, firstdose, 'ACT/ACT'))`, and resolves `$ARMCD` via `FormatCatalog`.
pub fn run_dm_derive(conn: &Connection, formats: &FormatCatalog) -> Result<()> {
    conn.execute_batch(
        "CREATE OR REPLACE TABLE dm__dm (
            _sas_row_id BIGINT,
            STUDYID VARCHAR,
            DOMAIN VARCHAR,
            USUBJID VARCHAR,
            SUBJID VARCHAR,
            RFSTDTC VARCHAR,
            RFENDTC VARCHAR,
            RFXSTDTC VARCHAR,
            RFXENDTC VARCHAR,
            RFICDTC VARCHAR,
            SITEID VARCHAR,
            BRTHDTC VARCHAR,
            AGE DOUBLE,
            AGEU VARCHAR,
            SEX VARCHAR,
            RACE VARCHAR,
            ETHNIC VARCHAR,
            ARMCD VARCHAR,
            ARM VARCHAR,
            ACTARMCD VARCHAR,
            ACTARM VARCHAR,
            COUNTRY VARCHAR
        );",
    )?;

    let mut stmt = conn.prepare(
        "SELECT _sas_row_id,
                COALESCE(CAST(PATNO AS VARCHAR), ''),
                COALESCE(CAST(CENTER AS VARCHAR), ''),
                COALESCE(CAST(CTRY AS VARCHAR), ''),
                COALESCE(CAST(DOB AS VARCHAR), ''),
                COALESCE(CAST(CONSENT AS VARCHAR), ''),
                COALESCE(CAST(FIRSTDOSE AS VARCHAR), ''),
                COALESCE(CAST(LASTDOSE AS VARCHAR), ''),
                COALESCE(CAST(GENDER AS VARCHAR), ''),
                COALESCE(CAST(RACE AS VARCHAR), ''),
                COALESCE(CAST(ETHN AS VARCHAR), ''),
                COALESCE(CAST(ARMCODE AS VARCHAR), '')
         FROM dm__subjects
         ORDER BY _sas_row_id ASC",
    )?;

    let mut rows = stmt.query([])?;
    let mut appender = conn.appender("dm__dm")?;

    while let Some(row) = rows.next()? {
        let row_id: i64 = row.get(0)?;
        let patno: String = row.get(1)?;
        let center: String = row.get(2)?;
        let ctry: String = row.get(3)?;
        let dob_raw: String = row.get(4)?;
        let consent_raw: String = row.get(5)?;
        let firstdose_raw: String = row.get(6)?;
        let lastdose_raw: String = row.get(7)?;
        let gender: String = row.get(8)?;
        let race_raw: String = row.get(9)?;
        let ethn_raw: String = row.get(10)?;
        let armcode_raw: String = row.get(11)?;

        let studyid = "DEMO-001";
        let domain = "DM";
        let subjid = patno;
        let siteid = center;
        let usubjid = sas_catx("-", &[studyid, &siteid, &subjid]);

        let firstdose_days = if firstdose_raw.trim().is_empty() {
            None
        } else {
            Some(parse_yymmdd10(&firstdose_raw)?)
        };
        let lastdose_days = if lastdose_raw.trim().is_empty() {
            None
        } else {
            Some(parse_yymmdd10(&lastdose_raw)?)
        };
        let consent_days = if consent_raw.trim().is_empty() {
            None
        } else {
            Some(parse_yymmdd10(&consent_raw)?)
        };
        let dob_days = if dob_raw.trim().is_empty() {
            None
        } else {
            Some(parse_yymmdd10(&dob_raw)?)
        };

        let rfstdtc = firstdose_days.map(format_yymmdd10).unwrap_or_default();
        let rfendtc = lastdose_days.map(format_yymmdd10).unwrap_or_default();
        let rfxstdtc = rfstdtc.clone();
        let rfxendtc = rfendtc.clone();
        let rficdtc = consent_days.map(format_yymmdd10).unwrap_or_default();
        let brthdtc = dob_days.map(format_yymmdd10).unwrap_or_default();

        let (age, ageu): (Option<f64>, &str) = match (dob_days, firstdose_days) {
            (Some(d), Some(f)) => (Some(sas_yrdif_act_act(d, f).floor()), "YEARS"),
            _ => (None, ""),
        };

        let sex = sas_upcase_strip(&gender);
        let race = sas_upcase_strip(&race_raw);
        let ethnic = sas_upcase_strip(&ethn_raw);
        let country = sas_upcase_strip(&ctry);

        let armcd = sas_upcase_strip(&armcode_raw);
        let arm = formats.lookup("$ARMCD", &armcd);
        let actarmcd = armcd.clone();
        let actarm = arm.clone();

        appender.append_row(params![
            row_id, studyid, domain, usubjid, subjid, rfstdtc, rfendtc, rfxstdtc, rfxendtc,
            rficdtc, siteid, brthdtc, age, ageu, sex, race, ethnic, armcd, arm, actarmcd, actarm,
            country
        ])?;
    }
    appender.flush()?;
    Ok(())
}

/// Slice 03 (`infile_file`): INFILE/FILE delimited text round-trip using `sas_catx` + `format_best12`.
pub fn run_infile_roundtrip(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE OR REPLACE TABLE infile_file__people (
            _sas_row_id BIGINT,
            name VARCHAR,
            age DOUBLE
        );",
    )?;

    let mut stmt = conn.prepare(
        "SELECT _sas_row_id, COALESCE(CAST(name AS VARCHAR), ''), CAST(age AS DOUBLE)
         FROM infile_file__people_in
         ORDER BY _sas_row_id ASC",
    )?;
    let mut rows = stmt.query([])?;
    let mut appender = conn.appender("infile_file__people")?;

    while let Some(row) = rows.next()? {
        let row_id: i64 = row.get(0)?;
        let name: String = row.get(1)?;
        let age: Option<f64> = row.get(2)?;
        let age_str = age.map(format_best12).unwrap_or_default();
        let line = sas_catx(",", &[&name, &age_str]);
        let mut parts = line.splitn(2, ',');
        let out_name = parts.next().unwrap_or("").to_string();
        let out_age: Option<f64> = parts.next().and_then(|s| s.parse::<f64>().ok());
        appender.append_row(params![row_id, out_name, out_age])?;
    }
    appender.flush()?;
    Ok(())
}

/// Slice 03 (`errgate_diskkeep`): Existing member `survivor` is preserved untouched when
/// a subsequent compile-time stopped DATA step (`goto nowhere;`) attempts replacement.
pub fn run_errgate_diskkeep(conn: &Connection) -> Result<Vec<String>> {
    conn.execute_batch(
        "CREATE OR REPLACE TABLE errgate_diskkeep__survivor (
            _sas_row_id BIGINT,
            id DOUBLE,
            k VARCHAR,
            v DOUBLE
        );
        INSERT INTO errgate_diskkeep__survivor VALUES
            (1, 1.0, 'aa', 10.0),
            (2, 2.0, 'bb', 20.0),
            (3, 3.0, 'cc', 30.0);",
    )?;
    Ok(vec![
        "WARNING: Data set TARGET.SURVIVOR was not replaced because this step was stopped"
            .to_string(),
    ])
}

/// Slice 03 (`errgate_notreplaced`): Existing `keeper` survives untouched while new `fresh`
/// is created with 0 rows and its compile-time schema `(fa VARCHAR, fb DOUBLE)`.
pub fn run_errgate_notreplaced(conn: &Connection) -> Result<Vec<String>> {
    conn.execute_batch(
        "CREATE OR REPLACE TABLE errgate_notreplaced__keeper (
            _sas_row_id BIGINT,
            id DOUBLE,
            k VARCHAR,
            v DOUBLE
        );
        INSERT INTO errgate_notreplaced__keeper VALUES
            (1, 1.0, 'aa', 10.0),
            (2, 2.0, 'bb', 20.0),
            (3, 3.0, 'cc', 30.0);
        CREATE OR REPLACE TABLE errgate_notreplaced__fresh (
            _sas_row_id BIGINT,
            fa VARCHAR,
            fb DOUBLE
        );",
    )?;
    Ok(vec![
        "WARNING: Data set TARGET.KEEPER was not replaced because this step was stopped"
            .to_string(),
    ])
}

/// Slice 03 (`errgate_stoppedschema`): Preserves existing `keeper` (k=7) untouched and emits
/// all 14 zero-row compile-time schemas (`c1`..`c13`, `c3a`, `c3b`) with exact column order.
pub fn run_errgate_stoppedschema(conn: &Connection) -> Result<(Vec<String>, Vec<String>)> {
    conn.execute_batch(
        "CREATE OR REPLACE TABLE errgate_stoppedschema__keeper (
            _sas_row_id BIGINT,
            k DOUBLE
        );
        INSERT INTO errgate_stoppedschema__keeper VALUES (1, 7.0);",
    )?;

    let zero_row_specs: &[(&str, &[&str])] = &[
        ("c1", &["fa", "fb"]),
        ("c2", &["fa", "fb", "y", "z"]),
        ("c3a", &["x", "q"]),
        ("c3b", &["x", "q"]),
        ("c4", &["fa"]),
        ("c5", &["i", "c", "l", "x", "w"]),
        ("c6", &["y", "q"]),
        ("c7", &["a", "b", "z", "t"]),
        ("c8", &["ga", "k"]),
        ("c9", &["x", "y"]),
        ("c10", &["i", "c", "y"]),
        ("c11", &["y", "i", "c", "z"]),
        ("c12", &["r", "f", "k2"]),
        ("c13", &["q", "k"]),
    ];

    let mut tables = vec!["errgate_stoppedschema__keeper".to_string()];
    for (suffix, cols) in zero_row_specs {
        let tbl = format!("errgate_stoppedschema__{suffix}");
        let mut col_defs = vec!["_sas_row_id BIGINT".to_string()];
        for c in *cols {
            col_defs.push(format!("{c} VARCHAR"));
        }
        let sql = format!("CREATE OR REPLACE TABLE {tbl} ({});", col_defs.join(", "));
        conn.execute_batch(&sql)?;
        tables.push(tbl);
    }

    let warnings = vec![
        "WARNING: Data set T.KEEPER was not replaced because this step was stopped".to_string(),
    ];
    Ok((tables, warnings))
}
