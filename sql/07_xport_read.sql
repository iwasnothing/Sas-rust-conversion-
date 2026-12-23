-- Stage 07: xport_read (DATA target.te; SET src.te; RUN;)
CREATE OR REPLACE TABLE xport_read__te AS
SELECT *
FROM xport_read__te_in
ORDER BY _sas_row_id ASC;
