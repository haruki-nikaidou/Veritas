-- Restart at $4 the clock of every upload in flight of member $1 in scope $2
-- whose key starts with $3. `~` sorts after every key character.
UPDATE "service_storage"."object" SET "created_at" = $4
WHERE "member_id" = $1 AND "scope" = $2
  AND "key" >= $3 AND "key" < $3::text || '~'
  AND "stored_at" IS NULL
