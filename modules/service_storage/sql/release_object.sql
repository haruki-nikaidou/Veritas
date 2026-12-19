-- Forget the object (member $1, scope $2, key $3) and give its bytes back.
WITH "gone" AS (
    DELETE FROM "service_storage"."object"
    WHERE "member_id" = $1 AND "scope" = $2 AND "key" = $3
    RETURNING "member_id", "size_bytes"
)
UPDATE "service_storage"."member_usage" u
SET "bytes" = u."bytes" - g."size_bytes"
FROM "gone" g
WHERE u."member_id" = g."member_id"
RETURNING u."member_id"
