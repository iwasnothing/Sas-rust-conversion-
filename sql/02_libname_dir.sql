-- Stage 02: libname_dir (DATA target.te; SET src.te; RUN;)
CREATE OR REPLACE TABLE libname_dir__te AS
SELECT *
FROM libname_dir__te_in
ORDER BY _sas_row_id ASC;
