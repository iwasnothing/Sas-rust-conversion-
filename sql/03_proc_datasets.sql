-- Stage 03: proc_datasets
-- APPEND base=base data=extra; MODIFY base; RENAME x=score; DELETE tmp; CHANGE base=combined;
CREATE OR REPLACE TABLE proc_datasets__proc_datasets AS
WITH combined AS (
    SELECT 0 AS _src_ord, _sas_row_id, CAST(id AS DOUBLE) AS id, CAST(x AS DOUBLE) AS score
    FROM proc_datasets__base
    UNION ALL
    SELECT 1 AS _src_ord, _sas_row_id, CAST(id AS DOUBLE) AS id, CAST(x AS DOUBLE) AS score
    FROM proc_datasets__extra
)
SELECT
    ROW_NUMBER() OVER (ORDER BY _src_ord ASC, _sas_row_id ASC)::BIGINT AS _sas_row_id,
    id,
    score
FROM combined
ORDER BY _src_ord ASC, _sas_row_id ASC;
