-- How far member $1 is in each episode of title $2 they opened, by number.
SELECT "watch"."member_id" AS "member_id: MemberId", "watch"."episode_id" AS "episode_id: EpisodeId",
    "watch"."position_ms", "watch"."duration_ms", "watch"."finished", "watch"."watched_at"
FROM "stream"."watch"
JOIN "stream"."episode" ON "episode"."id" = "watch"."episode_id"
WHERE "watch"."member_id" = $1 AND "episode"."title_id" = $2
ORDER BY "episode"."number"
