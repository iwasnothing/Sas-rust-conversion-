-- Stage 05: sql_bestfmt
-- PROC SQL: SELECT g, avg(v) AS m, sum(v) AS s, avg(v) / 3 AS third FROM d GROUP BY g ORDER BY g;
CREATE OR REPLACE TABLE sql_bestfmt__sql_bestfmt AS
WITH agg AS (
    SELECT
        CAST(g AS VARCHAR) AS g,
        CAST(AVG(v) AS DOUBLE) AS m,
        CAST(SUM(v) AS DOUBLE) AS s,
        CAST(AVG(v) / 3.0 AS DOUBLE) AS third
    FROM sql_bestfmt__d
    GROUP BY g
)
SELECT
    ROW_NUMBER() OVER (ORDER BY g ASC NULLS FIRST)::BIGINT AS _sas_row_id,
    g,
    m,
    s,
    third
FROM agg
ORDER BY g ASC NULLS FIRST;
