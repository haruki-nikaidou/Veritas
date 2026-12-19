SELECT "account_id" AS "account_id: AccountId", "owner_id" AS "owner_id: MemberId",
       "kind" AS "kind: InvestmentKind", "rate", "opened_on", "payout_on", "payout_amount",
       "min_hold_days", "notice_days", "payout_account_id" AS "payout_account_id: AccountId",
       "category_id" AS "category_id: CategoryId", "auto_record", "closed_on", "created_at"
FROM "bookkeeping"."investment"
WHERE "auto_record" AND "closed_on" IS NULL AND "payout_on" <= $1
  AND "payout_account_id" IS NOT NULL
ORDER BY "payout_on", "account_id"
LIMIT $2
