-- The subtitles of title $1's episodes, by language and label.
SELECT "subtitle"."id", "subtitle"."episode_id" AS "episode_id: EpisodeId", "subtitle"."language",
    "subtitle"."label", "subtitle"."size_bytes", "subtitle"."created_at"
FROM "stream"."subtitle"
JOIN "stream"."episode" ON "episode"."id" = "subtitle"."episode_id"
WHERE "episode"."title_id" = $1
ORDER BY "subtitle"."language", "subtitle"."label"
