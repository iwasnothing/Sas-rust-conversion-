use anyhow::Result;
use duckdb::Connection;

const SQL_01_CSV_NUMSORT: &str = include_str!("../../../../sql/01_csv_numsort.sql");
const SQL_02_LIBNAME_DIR: &str = include_str!("../../../../sql/02_libname_dir.sql");
const SQL_03_PROC_DATASETS: &str = include_str!("../../../../sql/03_proc_datasets.sql");
const SQL_04_SAS7BDAT_READ: &str = include_str!("../../../../sql/04_sas7bdat_read.sql");
const SQL_05_SQL_BESTFMT: &str = include_str!("../../../../sql/05_sql_bestfmt.sql");
const SQL_06_SQL_ORDERCASE: &str = include_str!("../../../../sql/06_sql_ordercase.sql");
const SQL_07_XPORT_READ: &str = include_str!("../../../../sql/07_xport_read.sql");

pub fn run_csv_numsort(conn: &Connection) -> Result<()> {
    conn.execute_batch(SQL_01_CSV_NUMSORT)?;
    Ok(())
}

pub fn run_libname_dir(conn: &Connection) -> Result<()> {
    conn.execute_batch(SQL_02_LIBNAME_DIR)?;
    Ok(())
}

pub fn run_proc_datasets(conn: &Connection) -> Result<()> {
    conn.execute_batch(SQL_03_PROC_DATASETS)?;
    conn.execute_batch("DROP TABLE IF EXISTS proc_datasets__tmp;")?;
    Ok(())
}

pub fn run_sas7bdat_read(conn: &Connection) -> Result<()> {
    conn.execute_batch(SQL_04_SAS7BDAT_READ)?;
    Ok(())
}

pub fn run_sql_bestfmt(conn: &Connection) -> Result<()> {
    conn.execute_batch(SQL_05_SQL_BESTFMT)?;
    Ok(())
}

pub fn run_sql_ordercase(conn: &Connection) -> Result<()> {
    conn.execute_batch(SQL_06_SQL_ORDERCASE)?;
    Ok(())
}

pub fn run_xport_read(conn: &Connection) -> Result<()> {
    conn.execute_batch(SQL_07_XPORT_READ)?;
    Ok(())
}
