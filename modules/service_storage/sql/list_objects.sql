-- The stored objects of member $1 in scope $2 whose key starts with $3 and
-- sorts after $4, by key; at most $5. `~` sorts after every key character.
SELECT "member_id", "scope", "key", "size_bytes", "created_at", "stored_at"
FROM "service_storage"."object"
WHERE "member_id" = $1 AND "scope" = $2
  AND "key" >= $3 AND "key" < $3::text || '~'
  AND ($4::text IS NULL OR "key" > $4)
  AND "stored_at" IS NOT NULL
ORDER BY "key"
LIMIT $5
