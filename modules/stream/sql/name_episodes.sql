-- Name the episodes of title $1 numbered $2 as $3 says, where they have no
-- name of their own.
UPDATE "stream"."episode" SET "name" = "given"."name"
FROM unnest($2::integer[], $3::text[]) AS "given" ("number", "name")
WHERE "episode"."title_id" = $1
    AND "episode"."number" = "given"."number"
    AND "episode"."name" = ''
