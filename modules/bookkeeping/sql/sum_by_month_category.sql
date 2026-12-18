SELECT date_trunc('month', t."occurred_on")::date AS "month!",
       t."kind" AS "kind: TransactionKind",
       t."category_id" AS "category_id: CategoryId",
       a."currency" AS "currency: CurrencyCode",
       sum(t."amount")::bigint AS "total!"
FROM "bookkeeping"."transaction" t
JOIN "bookkeeping"."account" a ON a."id" = t."account_id"
WHERE t."kind" <> 'transfer'
  AND ($1::uuid IS NULL OR t."owner_id" = $1)
  AND t."occurred_on" BETWEEN $2 AND $3
GROUP BY 1, 2, 3, 4
ORDER BY 1, 2
