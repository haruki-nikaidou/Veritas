-- Member $1's records embedded by model $2, nearest to $3 (pgvector's text
-- of a vector) by cosine distance first, only kind $4 when set, at most $5.
SELECT "id", "member_id" AS "member_id: MemberId", "kind" AS "kind: MemoryKind", "key",
    "content", "pinned", "embedding_ref", "created_at", "updated_at"
FROM "home_agent"."memory"
WHERE "member_id" = $1
    AND "embedding_ref" = $2
    AND ($4::text IS NULL OR "kind" = $4)
ORDER BY "embedding" <=> $3::text::vector
LIMIT $5
