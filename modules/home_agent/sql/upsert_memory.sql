-- Keep $5 as member $2's record $3/$4 at $7, replacing the one already
-- there. A replaced record loses its embedding: it no longer matches the
-- content.
INSERT INTO "home_agent"."memory"
    ("id", "member_id", "kind", "key", "content", "pinned", "created_at", "updated_at")
VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
ON CONFLICT ("member_id", "kind", "key") DO UPDATE
SET "content" = EXCLUDED."content",
    "pinned" = EXCLUDED."pinned",
    "updated_at" = EXCLUDED."updated_at",
    "embedding" = NULL,
    "embedding_ref" = NULL
RETURNING "id", "member_id" AS "member_id: MemberId", "kind" AS "kind: MemoryKind", "key",
    "content", "pinned", "embedding_ref", "created_at", "updated_at"
