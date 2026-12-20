-- Append the rows to session $1 as turn $2's, numbered on from its last
-- message: the n-th row gets the session's highest `seq` plus n. The first
-- `seq` written.
WITH "base" AS (
    SELECT coalesce(max("seq"), 0) AS "seq"
    FROM "home_agent"."message"
    WHERE "session_id" = $1
), "inserted" AS (
    INSERT INTO "home_agent"."message" ("id", "session_id", "seq", "turn_id", "kind", "content", "display")
    SELECT "row"."id", $1, "base"."seq" + "row"."ordinality", $2, "row"."kind", "row"."content", "row"."display"
    FROM "base",
        unnest($3::uuid[], $4::text[], $5::jsonb[], $6::jsonb[])
            WITH ORDINALITY AS "row" ("id", "kind", "content", "display", "ordinality")
    RETURNING "seq"
)
SELECT min("seq") AS "first"
FROM "inserted"
