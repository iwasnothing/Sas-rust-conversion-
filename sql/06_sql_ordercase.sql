-- Stage 06: sql_ordercase
-- PROC SQL: SELECT x, CASE WHEN x > 20 THEN 1 ELSE 2 END AS k FROM d
--           ORDER BY CASE WHEN x > 20 THEN 1 ELSE 2 END, x;
-- SAS semantics: NULL > 20 is false (k = 2) and missing sorts first (NULLS FIRST).
CREATE OR REPLACE TABLE sql_ordercase__sql_ordercase AS
SELECT
    ROW_NUMBER() OVER (
        ORDER BY CASE WHEN x > 20 THEN 1 ELSE 2 END ASC, x ASC NULLS FIRST, _sas_row_id ASC
    )::BIGINT AS _sas_row_id,
    CAST(x AS DOUBLE) AS x,
    CAST(CASE WHEN x > 20 THEN 1 ELSE 2 END AS DOUBLE) AS k
FROM sql_ordercase__d
ORDER BY CASE WHEN x > 20 THEN 1 ELSE 2 END ASC, x ASC NULLS FIRST, _sas_row_id ASC;
