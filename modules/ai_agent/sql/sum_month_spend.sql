-- What member $1 spent from hour $2 on, in nano-USD.
SELECT COALESCE(sum("cost_nano_usd"), 0)::bigint AS "spent!"
FROM "ai_agent"."usage_hourly"
WHERE "member_id" = $1 AND "hour" >= $2
