-- Lease the oldest queued task to lease $1 at $2 until $3. No row: nothing is
-- queued, or every queued task is being claimed by another runner.
UPDATE "ai_background_task"."task"
SET "state" = 'running', "lease_id" = $1, "lease_expires_at" = $3,
    "attempts" = "attempts" + 1, "started_at" = COALESCE("started_at", $2)
WHERE "id" = (
    SELECT "id" FROM "ai_background_task"."task"
    WHERE "state" = 'queued'
    ORDER BY "created_at"
    LIMIT 1
    FOR UPDATE SKIP LOCKED
)
RETURNING "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool", "arguments",
    "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope", "output_base", "label",
    "state" AS "state: TaskState", "cancel_requested", "attempts", "lease_id",
    "lease_expires_at", "progress", "log_tail", "exit_code", "failure" AS "failure: Failure",
    "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at", "ended_at"
