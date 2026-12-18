SELECT r."id" AS "id: RecurringPaymentId", r."owner_id" AS "owner_id: MemberId",
       r."account_id" AS "account_id: AccountId", r."kind" AS "kind: RecurringKind",
       r."name", r."platform", r."amount",
       r."transfer_account_id" AS "transfer_account_id: AccountId",
       r."category_id" AS "category_id: CategoryId", r."public", r."auto_record",
       r."interval_unit" AS "interval_unit: IntervalUnit", r."interval_count",
       r."start_on", r."end_on", r."next_due_on", r."note", r."created_at",
       a."currency" AS "currency: CurrencyCode"
FROM "bookkeeping"."recurring_payment" r
JOIN "bookkeeping"."account" a ON a."id" = r."account_id"
WHERE r."id" = $1
