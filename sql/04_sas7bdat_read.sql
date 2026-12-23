-- Stage 04: sas7bdat_read (DATA target.te; SET s.te; RUN;)
CREATE OR REPLACE TABLE sas7bdat_read__te AS
SELECT *
FROM sas7bdat_read__te_in
ORDER BY _sas_row_id ASC;
