CREATE SCHEMA IF NOT EXISTS "stream";

-- The platform's own bucket, which holds the packaged videos and the
-- subtitles. At most one row; none until an operator sets it.
CREATE TABLE "stream"."bucket" (
    "id" smallint PRIMARY KEY DEFAULT 1,
    -- `http://` or `https://`, without a path.
    "endpoint" text NOT NULL,
    "region" text NOT NULL,
    "bucket" text NOT NULL,
    -- `<endpoint>/<bucket>/<key>` rather than `<bucket>.<endpoint>/<key>`.
    "path_style" boolean NOT NULL,
    "access_key_id" text NOT NULL,
    -- The secret access key, sealed with the server's secret key.
    "secret_access_key_encrypted" bytea NOT NULL,
    "updated_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "bucket_single_row" CHECK ("id" = 1)
);

-- A work in the library: a film or a season of a series.
CREATE TABLE "stream"."title" (
    "id" uuid PRIMARY KEY,
    "name" text NOT NULL,
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "title_name_length" CHECK (char_length("name") BETWEEN 1 AND 200)
);
CREATE UNIQUE INDEX "title_name" ON "stream"."title" (lower("name"));

-- An episode of a title; a film is episode 1.
CREATE TABLE "stream"."episode" (
    "id" uuid PRIMARY KEY,
    "title_id" uuid NOT NULL REFERENCES "stream"."title" ("id") ON DELETE CASCADE,
    "number" integer NOT NULL,
    -- '' when the episode has no name of its own.
    "name" text NOT NULL DEFAULT '',
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "episode_number_range" CHECK ("number" BETWEEN 0 AND 9999),
    CONSTRAINT "episode_name_length" CHECK (char_length("name") <= 200),
    CONSTRAINT "episode_number" UNIQUE ("title_id", "number")
);

-- A file submitted for an episode, from its arrival to its end. A ready one is the episode's video.
CREATE TABLE "stream"."submission" (
    "id" uuid PRIMARY KEY,
    "episode_id" uuid NOT NULL REFERENCES "stream"."episode" ("id") ON DELETE CASCADE,
    -- Who submitted it; NULL once that member is purged.
    "member_id" uuid REFERENCES "membership"."member" ("id") ON DELETE SET NULL,
    -- 'grant': copied from a member's storage; 'upload': sent from a browser.
    "source" text NOT NULL,
    -- The grant's label, told the end; '' for an upload.
    "label" text NOT NULL DEFAULT '',
    "size_bytes" bigint NOT NULL,
    -- How much of the file the platform bucket holds while receiving.
    "received_bytes" bigint NOT NULL DEFAULT 0,
    "state" text NOT NULL DEFAULT 'receiving',
    -- How many times the stream agent claimed it.
    "attempts" integer NOT NULL DEFAULT 0,
    -- The stream agent's claim while packaging; NULL otherwise.
    "lease_id" uuid,
    -- UTC; when an unrenewed lease is taken for a lost agent.
    "lease_expires_at" timestamp,
    -- The stream agent's last word on its work; '' before it says any.
    "progress" text NOT NULL DEFAULT '',
    -- Why the file was refused; NULL unless refused.
    "refusal" text,
    -- A codec name or a number completing the refusal's sentence.
    "refusal_detail" text NOT NULL DEFAULT '',
    -- Why the work failed; NULL unless failed.
    "failure" text,
    -- Set once ready.
    "duration_ms" bigint,
    -- [{"kind","position","codec","codec_string","language","name","channels","width","height","bits_per_second","size_bytes"}]
    "tracks" jsonb NOT NULL DEFAULT '[]',
    -- [{"start_ms","title"}]
    "chapters" jsonb NOT NULL DEFAULT '[]',
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    -- The last sign of life while the server receives the file.
    "heartbeat_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    -- UTC; set once ready, refused or failed.
    "ended_at" timestamp,
    CONSTRAINT "submission_source" CHECK ("source" IN ('grant', 'upload')),
    CONSTRAINT "submission_size" CHECK ("size_bytes" > 0 AND "received_bytes" >= 0),
    CONSTRAINT "submission_state" CHECK ("state" IN ('receiving', 'queued', 'packaging', 'ready', 'refused', 'failed')),
    CONSTRAINT "submission_refusal_value" CHECK ("refusal" IN ('container', 'unreadable', 'no_video', 'many_videos', 'video_codec', 'no_audio', 'too_many_audio', 'audio_codec', 'key_frames', 'not_splittable')),
    CONSTRAINT "submission_failure_value" CHECK ("failure" IN ('receive', 'server_lost', 'agent_lost', 'source_missing', 'upload', 'agent')),
    CONSTRAINT "submission_lease" CHECK (("state" = 'packaging') = ("lease_id" IS NOT NULL) AND ("lease_id" IS NULL) = ("lease_expires_at" IS NULL)),
    CONSTRAINT "submission_ended" CHECK (("state" IN ('ready', 'refused', 'failed')) = ("ended_at" IS NOT NULL)),
    CONSTRAINT "submission_refused" CHECK (("state" = 'refused') = ("refusal" IS NOT NULL)),
    CONSTRAINT "submission_failed" CHECK (("state" = 'failed') = ("failure" IS NOT NULL)),
    CONSTRAINT "submission_ready" CHECK (("state" = 'ready') = ("duration_ms" IS NOT NULL)),
    CONSTRAINT "submission_tracks_array" CHECK (jsonb_typeof("tracks") = 'array'),
    CONSTRAINT "submission_chapters_array" CHECK (jsonb_typeof("chapters") = 'array')
);
-- An episode has one video, or one file on its way to being it.
CREATE UNIQUE INDEX "submission_live" ON "stream"."submission" ("episode_id") WHERE "state" IN ('receiving', 'queued', 'packaging', 'ready');
CREATE INDEX "submission_created" ON "stream"."submission" ("created_at" DESC);
CREATE INDEX "submission_member" ON "stream"."submission" ("member_id");
CREATE INDEX "submission_queued" ON "stream"."submission" ("created_at") WHERE "state" = 'queued';
CREATE INDEX "submission_packaging_lease" ON "stream"."submission" ("lease_expires_at") WHERE "state" = 'packaging';
CREATE INDEX "submission_receiving" ON "stream"."submission" ("heartbeat_at") WHERE "state" = 'receiving';

-- An external subtitle file of an episode, stored as WebVTT.
CREATE TABLE "stream"."subtitle" (
    "id" uuid PRIMARY KEY,
    "episode_id" uuid NOT NULL REFERENCES "stream"."episode" ("id") ON DELETE CASCADE,
    -- A BCP 47 language tag.
    "language" text NOT NULL,
    -- What the player's captions menu shows.
    "label" text NOT NULL,
    "size_bytes" bigint NOT NULL,
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "subtitle_language_format" CHECK ("language" ~ '^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$' AND char_length("language") <= 35),
    CONSTRAINT "subtitle_label_length" CHECK (char_length("label") BETWEEN 1 AND 100)
);
CREATE INDEX "subtitle_episode" ON "stream"."subtitle" ("episode_id");
