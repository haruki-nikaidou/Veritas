-- Charge $4 bytes to member $1 unless that takes it over $5, and record the
-- object (scope $2, key $3) as an upload in flight since $6. No row: over
-- the limit. A taken key is a unique violation, which charges nothing.
WITH "charged" AS (
    INSERT INTO "service_storage"."member_usage" ("member_id", "bytes")
    SELECT $1::uuid, $4::bigint WHERE $4::bigint <= $5::bigint
    ON CONFLICT ("member_id") DO UPDATE
    SET "bytes" = "member_usage"."bytes" + EXCLUDED."bytes"
    WHERE "member_usage"."bytes" + EXCLUDED."bytes" <= $5::bigint
    RETURNING "member_id"
)
INSERT INTO "service_storage"."object" ("member_id", "scope", "key", "size_bytes", "created_at")
SELECT c."member_id", $2, $3, $4::bigint, $6 FROM "charged" c
RETURNING "key"
