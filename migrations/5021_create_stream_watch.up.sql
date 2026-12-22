-- How far a member is in an episode: one row per member and episode, rewritten as they watch.
CREATE TABLE "stream"."watch" (
    "member_id" uuid NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    "episode_id" uuid NOT NULL REFERENCES "stream"."episode" ("id") ON DELETE CASCADE,
    "position_ms" bigint NOT NULL,
    -- The video's length when it was reported.
    "duration_ms" bigint NOT NULL,
    -- Within the last 2 minutes, or the last tenth of a shorter video.
    "finished" boolean NOT NULL GENERATED ALWAYS AS ("duration_ms" - "position_ms" <= LEAST(120000, "duration_ms" / 10)) STORED,
    "watched_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    PRIMARY KEY ("member_id", "episode_id"),
    CONSTRAINT "watch_position" CHECK ("duration_ms" > 0 AND "position_ms" BETWEEN 0 AND "duration_ms")
);
CREATE INDEX "watch_episode" ON "stream"."watch" ("episode_id");
CREATE INDEX "watch_member_recent" ON "stream"."watch" ("member_id", "watched_at" DESC);
