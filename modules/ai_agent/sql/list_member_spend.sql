-- The members with a budget of their own or with usage from hour $1 on,
-- the biggest spenders first.
SELECT
    COALESCE(b."member_id", s."member_id") AS "member_id!",
    b."monthly_micro_usd" AS "monthly_micro_usd?",
    COALESCE(s."spent", 0)::bigint AS "spent_nano_usd!"
FROM "ai_agent"."member_budget" b
FULL OUTER JOIN (
    SELECT "member_id", sum("cost_nano_usd") AS "spent"
    FROM "ai_agent"."usage_hourly"
    WHERE "hour" >= $1
    GROUP BY "member_id"
) s ON s."member_id" = b."member_id"
ORDER BY 3 DESC, 1
LIMIT 500
