-- At most $1 titles with a ready video, the one whose video became ready
-- last first.
SELECT "episode"."title_id" AS "title_id: TitleId"
FROM "stream"."submission"
JOIN "stream"."episode" ON "episode"."id" = "submission"."episode_id"
WHERE "submission"."state" = 'ready'
GROUP BY "episode"."title_id"
ORDER BY max("submission"."ended_at") DESC
LIMIT $1
