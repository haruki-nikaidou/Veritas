-- Member $1's bytes and objects by scope, the biggest first. Uploads in
-- flight count: they are charged.
SELECT "scope", sum("size_bytes")::bigint AS "bytes!", count(*) AS "objects!"
FROM "service_storage"."object"
WHERE "member_id" = $1
GROUP BY "scope"
ORDER BY 2 DESC, 1
