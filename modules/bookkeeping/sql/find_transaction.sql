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
WHERE t."id" = $1
