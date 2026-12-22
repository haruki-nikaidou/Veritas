-- Every title member $1 watched, once, with the episode they watched last
-- and how many they opened; the last watched first.
SELECT "title_id" AS "title_id!: TitleId", "episode_id" AS "episode_id!: EpisodeId",
    "number" AS "number!", "name" AS "name!", "episodes_watched" AS "episodes_watched!",
    "watched_at" AS "watched_at!"
FROM (
    SELECT DISTINCT ON ("episode"."title_id") "episode"."title_id", "episode"."id" AS "episode_id",
        "episode"."number", "episode"."name",
        count(*) OVER (PARTITION BY "episode"."title_id") AS "episodes_watched",
        "watch"."watched_at"
    FROM "stream"."watch"
    JOIN "stream"."episode" ON "episode"."id" = "watch"."episode_id"
    WHERE "watch"."member_id" = $1
    ORDER BY "episode"."title_id", "watch"."watched_at" DESC
) AS "last"
ORDER BY "watched_at" DESC
