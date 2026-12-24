ALTER TABLE "ai_agent"."usage_hourly" ADD COLUMN "reasoning_tokens" bigint NOT NULL DEFAULT 0;
ALTER TABLE "ai_agent"."usage_hourly" ALTER COLUMN "reasoning_tokens" DROP DEFAULT;
ALTER TABLE "ai_agent"."usage_hourly"
    RENAME COLUMN "cache_write_tokens" TO "cache_creation_input_tokens";

-- "input_tokens" includes the cached and cache-creation input again.
UPDATE "ai_agent"."usage_hourly"
SET "input_tokens" = "input_tokens" + "cached_input_tokens" + "cache_creation_input_tokens";
