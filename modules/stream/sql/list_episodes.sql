-- The episodes of title $1 by number, each with the state of its live
-- submission (at most one, by the `submission_live` index); NULL without one.
SELECT "episode"."id" AS "id: EpisodeId", "episode"."title_id" AS "title_id: TitleId",
    "episode"."number", "episode"."name", "episode"."created_at",
    "submission"."state" AS "state?: SubmissionState",
    "submission"."duration_ms" AS "duration_ms?",
    CASE WHEN "submission"."thumbnail" THEN "submission"."id" END AS "thumbnail_id?"
FROM "stream"."episode"
LEFT JOIN "stream"."submission"
    ON "submission"."episode_id" = "episode"."id"
    AND "submission"."state" IN ('receiving', 'queued', 'packaging', 'ready')
WHERE "episode"."title_id" = $1
ORDER BY "episode"."number"
