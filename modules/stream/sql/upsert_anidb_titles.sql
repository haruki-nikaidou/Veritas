-- Add the titles in $1..$5, or mark those there are as loaded at $6. No key
-- may come twice.
INSERT INTO "stream"."anidb_title" ("aid", "kind", "language", "title", "normalized", "loaded_at")
SELECT "given".*, $6::timestamp
FROM unnest($1::integer[], $2::text[], $3::text[], $4::text[], $5::text[]) AS "given"
ON CONFLICT ("aid", "kind", "language", "title") DO UPDATE SET
    "normalized" = EXCLUDED."normalized", "loaded_at" = EXCLUDED."loaded_at"
