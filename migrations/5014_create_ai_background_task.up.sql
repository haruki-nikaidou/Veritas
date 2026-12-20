CREATE SCHEMA IF NOT EXISTS "ai_background_task";

-- A tool run that outlives the reply that queued it.
CREATE TABLE "ai_background_task"."task" (
    "id"               uuid      PRIMARY KEY,
    -- Whose files it reads and writes.
    "member_id"        uuid      NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    "tool"             text      NOT NULL,
    "arguments"        text[]    NOT NULL,
    -- The redeemed read grants: `[{"name", "scope", "base", "directory"}]`.
    "inputs"           jsonb     NOT NULL,
    -- The redeemed write grant: a directory of `member_id` in `output_scope`.
    "output_scope"     text      NOT NULL,
    "output_base"      text      NOT NULL,
    -- The write grant's label: who is told the end.
    "label"            text      NOT NULL,
    "state"            text      NOT NULL DEFAULT 'queued',
    "cancel_requested" boolean   NOT NULL DEFAULT false,
    -- How many times a runner claimed it.
    "attempts"         integer   NOT NULL DEFAULT 0,
    -- The claim in force; NULL unless running.
    "lease_id"         uuid,
    "lease_expires_at" timestamp,
    "progress"         text      NOT NULL DEFAULT '',
    "log_tail"         text      NOT NULL DEFAULT '',
    "exit_code"        integer,
    -- NULL unless failed.
    "failure"          text,
    -- `[{"path", "size_bytes"}]` under the output directory: reserved while running, stored once succeeded.
    "outputs"          jsonb     NOT NULL DEFAULT '[]',
    "created_at"       timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    "started_at"       timestamp,
    "ended_at"         timestamp,
    CONSTRAINT "task_tool" CHECK ("tool" IN ('ffmpeg', 'ffprobe', 'mkvmerge', 'mkvextract', 'bdinfo')),
    CONSTRAINT "task_state" CHECK ("state" IN ('queued', 'running', 'succeeded', 'failed', 'cancelled')),
    CONSTRAINT "task_lease" CHECK (("state" = 'running') = ("lease_id" IS NOT NULL) AND ("lease_id" IS NULL) = ("lease_expires_at" IS NULL)),
    CONSTRAINT "task_ended" CHECK (("state" IN ('succeeded', 'failed', 'cancelled')) = ("ended_at" IS NOT NULL)),
    CONSTRAINT "task_failure" CHECK (("state" = 'failed') = ("failure" IS NOT NULL)),
    CONSTRAINT "task_inputs_array" CHECK (jsonb_typeof("inputs") = 'array'),
    CONSTRAINT "task_outputs_array" CHECK (jsonb_typeof("outputs") = 'array')
);

CREATE INDEX "task_member_created" ON "ai_background_task"."task" ("member_id", "created_at" DESC);
-- The runner's claim.
CREATE INDEX "task_queued" ON "ai_background_task"."task" ("created_at") WHERE "state" = 'queued';
-- The job that requeues tasks whose runner went away.
CREATE INDEX "task_running_lease" ON "ai_background_task"."task" ("lease_expires_at") WHERE "state" = 'running';
-- Two live tasks never write into one directory.
CREATE UNIQUE INDEX "task_active_output" ON "ai_background_task"."task" ("member_id", "output_scope", "output_base") WHERE "state" IN ('queued', 'running');
