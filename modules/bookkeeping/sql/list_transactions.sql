SELECT t."id" AS "id: TransactionId", t."owner_id" AS "owner_id: MemberId",
       t."account_id" AS "account_id: AccountId", t."kind" AS "kind: TransactionKind",
       t."amount", t."transfer_account_id" AS "transfer_account_id: AccountId",
       t."transfer_amount", t."category_id" AS "category_id: CategoryId", t."occurred_on",
       t."payee", t."note", t."public",
       t."recurring_payment_id" AS "recurring_payment_id: RecurringPaymentId",
       t."created_by" AS "created_by: MemberId", t."created_at",
       a."currency" AS "currency: CurrencyCode",
       ta."currency" AS "transfer_currency?: CurrencyCode"
FROM "bookkeeping"."transaction" t
JOIN "bookkeeping"."account" a ON a."id" = t."account_id"
LEFT JOIN "bookkeeping"."account" ta ON ta."id" = t."transfer_account_id"
WHERE ($1::uuid IS NULL OR t."owner_id" = $1 OR t."public")
  AND ($2::uuid IS NULL OR t."owner_id" = $2)
  AND ($3::uuid IS NULL OR t."account_id" = $3 OR t."transfer_account_id" = $3)
  AND ($4::uuid IS NULL OR t."category_id" = $4
       OR t."category_id" IN (SELECT c."id" FROM "bookkeeping"."category" c WHERE c."parent_id" = $4))
  AND ($5::text IS NULL OR t."kind" = $5)
  AND ($6::date IS NULL OR t."occurred_on" >= $6)
  AND ($7::date IS NULL OR t."occurred_on" <= $7)
  AND (NOT $8 OR t."public")
  AND ($9::date IS NULL OR (t."occurred_on", t."id") < ($9, $10::uuid))
ORDER BY t."occurred_on" DESC, t."id" DESC
LIMIT $11
