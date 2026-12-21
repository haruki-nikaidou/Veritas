-- A task with a job has no arguments to run it by: those not ended yet end here, and nobody is told.
UPDATE "ai_background_task"."task"
SET "state" = 'cancelled', "lease_id" = NULL, "lease_expires_at" = NULL,
    "ended_at" = (now() AT TIME ZONE 'UTC')
WHERE "state" IN ('queued', 'running');

ALTER TABLE "ai_background_task"."task"
    DROP CONSTRAINT "task_job",
    DROP CONSTRAINT "task_job_object";
ALTER TABLE "ai_background_task"."task" ALTER COLUMN "arguments" DROP DEFAULT;
ALTER TABLE "ai_background_task"."task" DROP COLUMN "job";
