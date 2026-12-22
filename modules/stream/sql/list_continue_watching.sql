-- Where member $1 goes on in each title they watch (only title $2 when set),
-- the last watched first, at most $3. "last" is the episode they watched
-- last in each title; "target" is that episode while it is unfinished, or
-- the next one by number, and has to have a ready video.
SELECT "last"."title_id" AS "title_id!: TitleId", "target"."id" AS "episode_id!: EpisodeId",
    "target"."number" AS "number!", "target"."name" AS "name!",
    CASE WHEN "last"."finished" THEN 0 ELSE LEAST("last"."position_ms", "target"."duration_ms") END
        AS "position_ms!",
    "target"."duration_ms" AS "duration_ms!", "last"."watched_at" AS "watched_at!",
    "target"."thumbnail_id" AS "thumbnail_id?"
FROM (
    SELECT DISTINCT ON ("episode"."title_id") "episode"."title_id", "episode"."id" AS "episode_id",
        "episode"."number", "watch"."position_ms", "watch"."finished", "watch"."watched_at"
    FROM "stream"."watch"
    JOIN "stream"."episode" ON "episode"."id" = "watch"."episode_id"
    WHERE "watch"."member_id" = $1 AND ($2::uuid IS NULL OR "episode"."title_id" = $2)
    ORDER BY "episode"."title_id", "watch"."watched_at" DESC
) AS "last"
CROSS JOIN LATERAL (
    SELECT "episode"."id", "episode"."number", "episode"."name", "submission"."duration_ms",
        CASE WHEN "submission"."thumbnail" THEN "submission"."id" END AS "thumbnail_id"
    FROM "stream"."episode"
    JOIN "stream"."submission"
        ON "submission"."episode_id" = "episode"."id" AND "submission"."state" = 'ready'
    WHERE "episode"."title_id" = "last"."title_id"
        AND CASE
            WHEN "last"."finished" THEN "episode"."number" > "last"."number"
            ELSE "episode"."id" = "last"."episode_id"
        END
    ORDER BY "episode"."number"
    LIMIT 1
) AS "target"
ORDER BY "last"."watched_at" DESC
LIMIT $3
