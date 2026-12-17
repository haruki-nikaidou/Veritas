-- Count the calls in $5.. not counted before into the row of member $1,
-- hour $2, provider $3 and model $4. `call_id`s must be distinct.
WITH "fresh" AS (
    INSERT INTO "ai_agent"."usage_receipt" ("call_id")
    SELECT "c" FROM unnest($5::uuid[]) AS "c"
    ON CONFLICT ("call_id") DO NOTHING
    RETURNING "call_id"
), "delta" AS (
    SELECT
        count(*)::bigint AS "requests",
        COALESCE(sum(u."input_tokens"), 0)::bigint AS "input_tokens",
        COALESCE(sum(u."cached_input_tokens"), 0)::bigint AS "cached_input_tokens",
        COALESCE(sum(u."cache_creation_input_tokens"), 0)::bigint AS "cache_creation_input_tokens",
        COALESCE(sum(u."output_tokens"), 0)::bigint AS "output_tokens",
        COALESCE(sum(u."reasoning_tokens"), 0)::bigint AS "reasoning_tokens",
        COALESCE(sum(u."cost_nano_usd"), 0)::bigint AS "cost_nano_usd"
    FROM unnest(
        $5::uuid[], $6::bigint[], $7::bigint[], $8::bigint[], $9::bigint[], $10::bigint[], $11::bigint[]
    ) AS u (
        "call_id", "input_tokens", "cached_input_tokens", "cache_creation_input_tokens",
        "output_tokens", "reasoning_tokens", "cost_nano_usd"
    )
    JOIN "fresh" USING ("call_id")
)
INSERT INTO "ai_agent"."usage_hourly" (
    "member_id", "hour", "provider", "model", "requests", "input_tokens", "cached_input_tokens",
    "cache_creation_input_tokens", "output_tokens", "reasoning_tokens", "cost_nano_usd"
)
SELECT $1, $2, $3, $4, d."requests", d."input_tokens", d."cached_input_tokens",
    d."cache_creation_input_tokens", d."output_tokens", d."reasoning_tokens", d."cost_nano_usd"
FROM "delta" d
WHERE d."requests" > 0
ON CONFLICT ("member_id", "hour", "provider", "model") DO UPDATE SET
    "requests" = "usage_hourly"."requests" + EXCLUDED."requests",
    "input_tokens" = "usage_hourly"."input_tokens" + EXCLUDED."input_tokens",
    "cached_input_tokens" = "usage_hourly"."cached_input_tokens" + EXCLUDED."cached_input_tokens",
    "cache_creation_input_tokens" =
        "usage_hourly"."cache_creation_input_tokens" + EXCLUDED."cache_creation_input_tokens",
    "output_tokens" = "usage_hourly"."output_tokens" + EXCLUDED."output_tokens",
    "reasoning_tokens" = "usage_hourly"."reasoning_tokens" + EXCLUDED."reasoning_tokens",
    "cost_nano_usd" = "usage_hourly"."cost_nano_usd" + EXCLUDED."cost_nano_usd"
