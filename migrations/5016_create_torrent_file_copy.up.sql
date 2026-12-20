-- A copy of chosen files of a torrent into a member's storage, done by the torrent agent.
CREATE TABLE "torrent"."file_copy" (
    "id"          uuid      PRIMARY KEY,
    "member_id"   uuid      NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- Not a foreign key: the torrent may be removed while its copy is kept.
    "info_hash"   text      NOT NULL,
    -- The redeemed write grant: a directory of `member_id` in `scope`, and the grant's label.
    "scope"       text      NOT NULL,
    "base"        text      NOT NULL,
    "label"       text      NOT NULL,
    -- `[{"index", "path", "size_bytes"}]`, `path` under `base`.
    "files"       jsonb     NOT NULL,
    "state"       text      NOT NULL DEFAULT 'running',
    "bytes_done"  bigint    NOT NULL DEFAULT 0,
    "bytes_total" bigint    NOT NULL,
    -- NULL unless failed.
    "failure"     text,
    "created_at"  timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    -- When the agent last reported; a running copy silent for 10 minutes is lost.
    "renewed_at"  timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    "ended_at"    timestamp,
    CONSTRAINT "file_copy_state" CHECK ("state" IN ('running', 'succeeded', 'failed')),
    CONSTRAINT "file_copy_ended" CHECK (("state" = 'running') = ("ended_at" IS NULL)),
    CONSTRAINT "file_copy_failure" CHECK (("state" = 'failed') = ("failure" IS NOT NULL)),
    CONSTRAINT "file_copy_failure_reason" CHECK ("failure" IN ('no_storage', 'file_missing', 'file_changed', 'upload', 'agent_lost', 'not_taken')),
    CONSTRAINT "file_copy_info_hash" CHECK ("info_hash" ~ '^[0-9a-f]{40}$'),
    CONSTRAINT "file_copy_files_array" CHECK (jsonb_typeof("files") = 'array')
);

CREATE INDEX "file_copy_member_created" ON "torrent"."file_copy" ("member_id", "created_at" DESC);
-- The job that fails copies the agent stopped reporting.
CREATE INDEX "file_copy_running" ON "torrent"."file_copy" ("renewed_at") WHERE "state" = 'running';
