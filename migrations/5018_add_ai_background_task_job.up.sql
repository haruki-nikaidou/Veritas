-- What the task does, as its tool's typed job: `{"tool", …}`, read by the runner alone to build the
-- tool's command line. NULL only for a task queued before typed jobs, whose free arguments stay in
-- "arguments".
ALTER TABLE "ai_background_task"."task" ADD COLUMN "job" jsonb;
-- No longer written or read.
ALTER TABLE "ai_background_task"."task" ALTER COLUMN "arguments" SET DEFAULT '{}';

-- A task with free arguments is never run again: those not ended yet end here, and nobody is told.
UPDATE "ai_background_task"."task"
SET "state" = 'cancelled', "lease_id" = NULL, "lease_expires_at" = NULL,
    "ended_at" = (now() AT TIME ZONE 'UTC')
WHERE "state" IN ('queued', 'running');

ALTER TABLE "ai_background_task"."task"
    ADD CONSTRAINT "task_job" CHECK ("job" IS NOT NULL OR "state" IN ('succeeded', 'failed', 'cancelled')),
    ADD CONSTRAINT "task_job_object" CHECK (jsonb_typeof("job") = 'object');
