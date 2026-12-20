-- Store $2, pgvector's text of a vector, as record $1's embedding written
-- by model $3. sqlx has no `vector` type, so it travels as text.
UPDATE "home_agent"."memory"
SET "embedding" = $2::text::vector, "embedding_ref" = $3
WHERE "id" = $1
