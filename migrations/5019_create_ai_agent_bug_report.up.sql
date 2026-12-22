-- What agents reported about Veritas's tools: bugs and wrong behaviour.
CREATE TABLE "ai_agent"."bug_report" (
    "id"         uuid      PRIMARY KEY,
    "title"      text      NOT NULL,
    -- Markdown.
    "body"       text      NOT NULL,
    -- What the agent that filed it edits it with, for a while after "created_at"; shown to nobody else.
    "edit_key"   uuid      NOT NULL UNIQUE,
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC')
);
