-- Stage 01: csv_numsort (PROC SORT DATA=src.nums OUT=target.sorted; BY id; RUN;)
-- SAS semantics: missing (NULL) sorts strictly less than -infinity (NULLS FIRST),
-- ties preserve original _sas_row_id order.
CREATE OR REPLACE TABLE csv_numsort__sorted AS
SELECT
    ROW_NUMBER() OVER (ORDER BY id ASC NULLS FIRST, _sas_row_id ASC)::BIGINT AS _sas_row_id,
    CAST(id AS DOUBLE) AS id,
    CAST(val AS VARCHAR) AS val
FROM csv_numsort__nums
ORDER BY id ASC NULLS FIRST, _sas_row_id ASC;
