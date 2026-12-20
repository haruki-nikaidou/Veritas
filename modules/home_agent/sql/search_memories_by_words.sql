-- Member $1's records ranked by how many of the patterns $2 (escaped
-- `ILIKE` patterns, `%word%`) match their key or content, then the newest;
-- a record matching none is left out. Only kind $3 when set, at most $4.
SELECT "id", "member_id" AS "member_id: MemberId", "kind" AS "kind: MemoryKind", "key",
    "content", "pinned", "embedding_ref", "created_at", "updated_at"
FROM (
    SELECT "memory".*,
        (
            SELECT count(*)
            FROM unnest($2::text[]) AS "word" ("pattern")
            WHERE "memory"."key" ILIKE "word"."pattern"
                OR "memory"."content" ILIKE "word"."pattern"
        ) AS "matches"
    FROM "home_agent"."memory" AS "memory"
    WHERE "memory"."member_id" = $1
        AND ($3::text IS NULL OR "memory"."kind" = $3)
) AS "ranked"
WHERE "matches" > 0
ORDER BY "matches" DESC, "updated_at" DESC
LIMIT $4
