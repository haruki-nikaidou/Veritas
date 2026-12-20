-- Ask for `toolset.op` with `args` ($3, $4, $5) in session $2 as approval
-- $1, unless the same request is pending: the pending row's ID either way.
WITH "existing" AS (
    SELECT "id"
    FROM "home_agent"."approval"
    WHERE "session_id" = $2 AND "toolset" = $3 AND "op" = $4 AND "args" = $5
        AND "state" = 'pending'
    LIMIT 1
), "inserted" AS (
    INSERT INTO "home_agent"."approval" ("id", "session_id", "toolset", "op", "args")
    SELECT $1, $2, $3, $4, $5
    WHERE NOT EXISTS (SELECT 1 FROM "existing")
    RETURNING "id"
)
SELECT "id" AS "id!" FROM "existing"
UNION ALL
SELECT "id" AS "id!" FROM "inserted"
