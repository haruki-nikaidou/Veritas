-- Lease the oldest queued submission to lease $1 until $2. No row: nothing is
-- queued, or every queued submission is being claimed by another agent.
UPDATE "stream"."submission"
SET "state" = 'packaging', "lease_id" = $1, "lease_expires_at" = $2,
    "attempts" = "attempts" + 1, "progress" = ''
WHERE "id" = (
    SELECT "id" FROM "stream"."submission"
    WHERE "state" = 'queued'
    ORDER BY "created_at"
    LIMIT 1
    FOR UPDATE SKIP LOCKED
)
RETURNING "id", "episode_id" AS "episode_id: EpisodeId",
    "member_id" AS "member_id: MemberId", "source" AS "source: SubmissionSource",
    "label", "size_bytes", "received_bytes", "state" AS "state: SubmissionState",
    "attempts", "lease_id", "lease_expires_at", "progress",
    "refusal" AS "refusal: Refusal", "refusal_detail",
    "failure" AS "failure: Failure", "duration_ms",
    "tracks" AS "tracks: Json<Vec<Track>>",
    "chapters" AS "chapters: Json<Vec<Chapter>>", "created_at", "heartbeat_at",
    "ended_at", "thumbnail"
