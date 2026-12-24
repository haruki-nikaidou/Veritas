-- Tokens all the session's model calls read and wrote, summaries and titles included.
ALTER TABLE "home_agent"."session" ADD COLUMN "total_tokens" bigint NOT NULL DEFAULT 0;
ALTER TABLE "home_agent"."session" ADD CONSTRAINT "session_total_tokens_not_negative"
    CHECK ("total_tokens" >= 0);

-- Earlier calls were not counted by session: start from the last one, the only count kept.
UPDATE "home_agent"."session" SET "total_tokens" = "context_tokens";
