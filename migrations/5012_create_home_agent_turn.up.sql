-- A turn of a home agent session, and how it ended. A turn's messages are
-- kept as it goes; this row says whether it is still going.
CREATE TABLE "home_agent"."turn" (
    "id"         uuid      PRIMARY KEY,
    "session_id" uuid      NOT NULL REFERENCES "home_agent"."session" ("id") ON DELETE CASCADE,
    -- `running` until it ends; `interrupted` once found running after the process running it stopped.
    "state"      text      NOT NULL DEFAULT 'running',
    "started_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    -- NULL while running.
    "ended_at"   timestamp,
    CONSTRAINT "turn_state" CHECK ("state" IN ('running', 'finished', 'failed', 'cancelled', 'interrupted')),
    CONSTRAINT "turn_ended" CHECK (("state" = 'running') = ("ended_at" IS NULL))
);

CREATE INDEX "turn_session_state" ON "home_agent"."turn" ("session_id", "state");
