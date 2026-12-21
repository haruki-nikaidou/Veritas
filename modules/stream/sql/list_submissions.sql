-- The newest $1 submissions, each with its episode's number and its title's
-- name.
SELECT "submission"."id", "submission"."episode_id" AS "episode_id: EpisodeId",
    "title"."name" AS "title_name", "episode"."number" AS "episode_number",
    "submission"."source" AS "source: SubmissionSource",
    "submission"."state" AS "state: SubmissionState",
    "submission"."size_bytes", "submission"."received_bytes", "submission"."progress",
    "submission"."refusal" AS "refusal: Refusal", "submission"."refusal_detail",
    "submission"."failure" AS "failure: Failure", "submission"."created_at"
FROM "stream"."submission"
JOIN "stream"."episode" ON "episode"."id" = "submission"."episode_id"
JOIN "stream"."title" ON "title"."id" = "episode"."title_id"
ORDER BY "submission"."created_at" DESC
LIMIT $1
