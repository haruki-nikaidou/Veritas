-- Member $1's usage from hour $2 on, by provider and model, the costliest
-- first.
SELECT
    "provider",
    "model",
    sum("requests")::bigint AS "requests!",
    sum("input_tokens")::bigint AS "input_tokens!",
    sum("cached_input_tokens")::bigint AS "cached_input_tokens!",
    sum("cache_creation_input_tokens")::bigint AS "cache_creation_input_tokens!",
    sum("output_tokens")::bigint AS "output_tokens!",
    sum("reasoning_tokens")::bigint AS "reasoning_tokens!",
    sum("cost_nano_usd")::bigint AS "cost_nano_usd!"
FROM "ai_agent"."usage_hourly"
WHERE "member_id" = $1 AND "hour" >= $2
GROUP BY "provider", "model"
ORDER BY sum("cost_nano_usd") DESC, "provider", "model"
