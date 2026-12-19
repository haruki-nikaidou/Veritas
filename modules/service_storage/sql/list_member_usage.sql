-- The members with a limit of their own or with bytes stored, the biggest first.
SELECT
    COALESCE(q."member_id", u."member_id") AS "member_id!",
    q."limit_bytes" AS "limit_bytes?",
    COALESCE(u."bytes", 0)::bigint AS "used_bytes!"
FROM "service_storage"."member_quota" q
FULL OUTER JOIN "service_storage"."member_usage" u ON u."member_id" = q."member_id"
WHERE q."member_id" IS NOT NULL OR u."bytes" > 0
ORDER BY 3 DESC, 1
LIMIT 500
