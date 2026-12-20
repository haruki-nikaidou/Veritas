-- The sign-in session of the caller that started the turn; NULL for turns older than this column.
ALTER TABLE "home_agent"."turn" ADD COLUMN "sign_in" uuid;

-- The end of a copy or task, to be told to the agent in its conversation.
CREATE TABLE "home_agent"."work_notice" (
    -- The work's own ID, so an end told twice is kept once.
    "id"           uuid      PRIMARY KEY,
    "session_id"   uuid      NOT NULL REFERENCES "home_agent"."session" ("id") ON DELETE CASCADE,
    -- The sign-in session a turn answering it runs as; NULL: unknown, it waits for the member.
    "sign_in"      uuid,
    "text"         text      NOT NULL,
    "created_at"   timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    -- When a turn was told; NULL: waiting.
    "delivered_at" timestamp,
    CONSTRAINT "work_notice_text_length" CHECK (char_length("text") BETWEEN 1 AND 4000)
);

CREATE INDEX "work_notice_waiting" ON "home_agent"."work_notice" ("session_id", "created_at") WHERE "delivered_at" IS NULL;
