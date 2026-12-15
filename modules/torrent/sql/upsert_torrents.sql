INSERT INTO "torrent"."torrent" ("info_hash", "name")
SELECT * FROM unnest($1::text[], $2::text[])
ON CONFLICT ("info_hash") DO UPDATE SET "name" = EXCLUDED."name"
WHERE "torrent"."torrent"."name" IS DISTINCT FROM EXCLUDED."name"
RETURNING "info_hash" AS "info_hash: InfoHash"
