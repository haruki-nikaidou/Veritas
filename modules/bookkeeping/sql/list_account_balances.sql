SELECT a."id" AS "id: AccountId", a."owner_id" AS "owner_id: MemberId", a."name",
       a."kind" AS "kind: AccountKind", a."currency" AS "currency: CurrencyCode",
       a."opening_balance", a."note", a."archived_at", a."created_at",
       a."institution_id" AS "institution_id: InstitutionId", i."name" AS "institution_name?",
       (a."opening_balance"
        + COALESCE((SELECT sum(CASE t."kind" WHEN 'income' THEN t."amount" ELSE -t."amount" END)
                    FROM "bookkeeping"."transaction" t WHERE t."account_id" = a."id"), 0)
        + COALESCE((SELECT sum(t."transfer_amount")
                    FROM "bookkeeping"."transaction" t WHERE t."transfer_account_id" = a."id"), 0)
       )::bigint AS "balance!",
       c."exponent", c."rate"
FROM "bookkeeping"."account" a
JOIN "bookkeeping"."currency" c ON c."code" = a."currency"
LEFT JOIN "bookkeeping"."institution" i ON i."id" = a."institution_id"
WHERE ($1::uuid IS NULL OR a."id" = $1)
  AND ($2::uuid IS NULL OR a."owner_id" = $2)
  AND ($3 OR a."archived_at" IS NULL)
ORDER BY a."owner_id", lower(i."name") NULLS LAST, lower(a."name")
