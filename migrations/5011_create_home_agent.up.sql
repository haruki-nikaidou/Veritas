-- The home agent: a member's conversations with their agent, the approvals
-- it asks for, what it keeps about the member, and the web search backend.
-- `vector` (pgvector) stores the records' embeddings.
CREATE EXTENSION IF NOT EXISTS "vector";
CREATE SCHEMA IF NOT EXISTS "home_agent";

-- A conversation between a member and their agent.
CREATE TABLE "home_agent"."session" (
    "id"                  uuid      PRIMARY KEY,
    "member_id"           uuid      NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- Empty until the first message names it.
    "title"               text      NOT NULL DEFAULT '',
    -- NULL: the default model of `@ai_agent/agent`; also once the model is deleted.
    "model_id"            uuid      REFERENCES "ai_agent"."model" ("id") ON DELETE SET NULL,
    -- Namespaces of the toolsets the session's scripts may use.
    "toolsets"            text[]    NOT NULL,
    -- Whether its scripts may fetch public URLs.
    "internet"            boolean   NOT NULL,
    -- What the messages up to `summary_through_seq` said; NULL before the first summary.
    "summary"             text,
    "summary_through_seq" bigint    NOT NULL DEFAULT 0,
    -- Tokens the session's last model call read and wrote.
    "context_tokens"      bigint    NOT NULL DEFAULT 0,
    "created_at"          timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    "updated_at"          timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "session_title_length" CHECK (char_length("title") <= 120),
    CONSTRAINT "session_summary_seq_not_negative" CHECK ("summary_through_seq" >= 0),
    CONSTRAINT "session_context_tokens_not_negative" CHECK ("context_tokens" >= 0)
);

CREATE INDEX "session_member_updated" ON "home_agent"."session" ("member_id", "updated_at" DESC);
CREATE INDEX "session_model" ON "home_agent"."session" ("model_id");

-- What a session's turns said, in order.
CREATE TABLE "home_agent"."message" (
    "id"         uuid      PRIMARY KEY,
    "session_id" uuid      NOT NULL REFERENCES "home_agent"."session" ("id") ON DELETE CASCADE,
    -- Order within the session, from 1.
    "seq"        bigint    NOT NULL,
    -- The turn that wrote it.
    "turn_id"    uuid      NOT NULL,
    "kind"       text      NOT NULL,
    -- The message as the model read or wrote it (rig's `Message`); NULL for a notice.
    "content"    jsonb,
    -- What the member is shown where `content` does not say it: a user message's own text and attachments, a notice's reason.
    "display"    jsonb,
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "message_session_seq" UNIQUE ("session_id", "seq"),
    CONSTRAINT "message_kind" CHECK ("kind" IN ('user', 'assistant', 'tool', 'notice')),
    CONSTRAINT "message_content_presence" CHECK (("kind" = 'notice') = ("content" IS NULL)),
    CONSTRAINT "message_seq_positive" CHECK ("seq" > 0)
);

-- A destructive operation the agent asked the member to allow.
CREATE TABLE "home_agent"."approval" (
    "id"         uuid      PRIMARY KEY,
    "session_id" uuid      NOT NULL REFERENCES "home_agent"."session" ("id") ON DELETE CASCADE,
    "toolset"    text      NOT NULL,
    "op"         text      NOT NULL,
    -- The operation's argument; an approval holds for exactly this value.
    "args"       jsonb     NOT NULL,
    "state"      text      NOT NULL DEFAULT 'pending',
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    -- NULL while pending.
    "decided_at" timestamp,
    CONSTRAINT "approval_state" CHECK ("state" IN ('pending', 'approved', 'denied', 'used')),
    CONSTRAINT "approval_decided" CHECK (("state" = 'pending') = ("decided_at" IS NULL))
);

CREATE INDEX "approval_session_state" ON "home_agent"."approval" ("session_id", "state");

-- What the agent keeps about a member, one record per kind and key.
CREATE TABLE "home_agent"."memory" (
    "id"            uuid      PRIMARY KEY,
    "member_id"     uuid      NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    "kind"          text      NOT NULL,
    "key"           text      NOT NULL,
    "content"       text      NOT NULL,
    -- Shown to the agent in every session.
    "pinned"        boolean   NOT NULL DEFAULT false,
    -- NULL until embedded, and without an embedding model.
    "embedding"     vector,
    -- The embedding model that wrote `embedding`: `<provider>/<model>/<dimensions>`.
    "embedding_ref" text,
    "created_at"    timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    "updated_at"    timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "memory_member_kind_key" UNIQUE ("member_id", "kind", "key"),
    CONSTRAINT "memory_kind" CHECK ("kind" IN ('profile', 'preference', 'fact', 'note')),
    CONSTRAINT "memory_key_length" CHECK (char_length("key") BETWEEN 1 AND 120),
    CONSTRAINT "memory_content_length" CHECK (char_length("content") BETWEEN 1 AND 2000),
    CONSTRAINT "memory_embedding_ref" CHECK (("embedding" IS NULL) = ("embedding_ref" IS NULL))
);

-- The web search backend. At most one row; without one, there is no search.
CREATE TABLE "home_agent"."search_backend" (
    "id"                smallint  PRIMARY KEY DEFAULT 1,
    "provider"          text      NOT NULL,
    -- SearXNG's address; NULL for Brave.
    "base_url"          text,
    -- Brave's key, encrypted under MAILER_SECRET_KEY; NULL for SearXNG.
    "api_key_encrypted" bytea,
    "updated_at"        timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "search_backend_single_row" CHECK ("id" = 1),
    CONSTRAINT "search_backend_provider" CHECK ("provider" IN ('searxng', 'brave')),
    CONSTRAINT "search_backend_fields" CHECK (
        ("provider" = 'searxng' AND "base_url" IS NOT NULL AND "api_key_encrypted" IS NULL)
        OR ("provider" = 'brave' AND "base_url" IS NULL AND "api_key_encrypted" IS NOT NULL)
    )
);
