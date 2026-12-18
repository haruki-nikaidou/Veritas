INSERT INTO "bookkeeping"."currency" ("code", "exponent", "rate", "is_base")
SELECT $1, $2, CASE WHEN f."first" THEN 1 ELSE $3::numeric END, f."first"
FROM (SELECT NOT EXISTS (SELECT 1 FROM "bookkeeping"."currency") AS "first") f
RETURNING "code" AS "code: CurrencyCode", "exponent", "rate", "is_base", "updated_at"
