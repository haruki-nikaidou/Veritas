-- Usage is counted in four kinds of tokens that do not overlap, one per price of `ai_agent.model`:
-- a call's input is split into what was read from the provider's cache, what was written to it, and
-- the rest. The usage counted so far is dropped, and with it what members spent this month.
TRUNCATE "ai_agent"."usage_hourly", "ai_agent"."usage_receipt";

ALTER TABLE "ai_agent"."usage_hourly"
    RENAME COLUMN "cache_creation_input_tokens" TO "cache_write_tokens";
-- Reasoning is part of the output, and priced as such.
ALTER TABLE "ai_agent"."usage_hourly" DROP COLUMN "reasoning_tokens";
