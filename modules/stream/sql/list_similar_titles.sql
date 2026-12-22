-- At most $2 titles member $1 has not opened and can watch, that share a tag
-- or the category of titles they opened. A tag weighs as many points as
-- opened titles carry it, and so does a category; the most points first.
WITH "watched" AS (
    SELECT DISTINCT "episode"."title_id" AS "id"
    FROM "stream"."watch"
    JOIN "stream"."episode" ON "episode"."id" = "watch"."episode_id"
    WHERE "watch"."member_id" = $1
), "tag_weight" AS (
    SELECT "given"."tag", count(*) AS "weight"
    FROM "stream"."title"
    JOIN "watched" USING ("id")
    CROSS JOIN LATERAL unnest("title"."tags") AS "given" ("tag")
    GROUP BY "given"."tag"
), "category_weight" AS (
    SELECT "title"."category", count(*) AS "weight"
    FROM "stream"."title"
    JOIN "watched" USING ("id")
    WHERE "title"."category" <> ''
    GROUP BY "title"."category"
)
SELECT "title"."id" AS "id: TitleId"
FROM "stream"."title"
CROSS JOIN LATERAL (
    SELECT
        COALESCE((
            SELECT sum("tag_weight"."weight") FROM "tag_weight"
            WHERE "tag_weight"."tag" = ANY("title"."tags")
        ), 0) + COALESCE((
            SELECT "category_weight"."weight" FROM "category_weight"
            WHERE "category_weight"."category" = "title"."category"
        ), 0) AS "score"
) AS "scored"
WHERE "scored"."score" > 0
    AND NOT EXISTS (SELECT FROM "watched" WHERE "watched"."id" = "title"."id")
    AND EXISTS (
        SELECT FROM "stream"."episode"
        JOIN "stream"."submission" ON "submission"."episode_id" = "episode"."id"
        WHERE "episode"."title_id" = "title"."id" AND "submission"."state" = 'ready'
    )
ORDER BY "scored"."score" DESC, lower("title"."name")
LIMIT $2
