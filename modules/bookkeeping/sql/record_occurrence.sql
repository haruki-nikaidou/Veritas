WITH due AS (
    SELECT r."id", r."owner_id", r."account_id", r."transfer_account_id", r."category_id",
           r."name", r."public"
    FROM "bookkeeping"."recurring_payment" r
    WHERE r."id" = $1 AND r."next_due_on" = $2
    FOR UPDATE
), advanced AS (
    UPDATE "bookkeeping"."recurring_payment" r SET "next_due_on" = $3
    FROM due WHERE r."id" = due."id"
)
INSERT INTO "bookkeeping"."transaction"
    ("id", "owner_id", "account_id", "kind", "amount", "transfer_account_id", "transfer_amount",
     "category_id", "occurred_on", "payee", "public", "recurring_payment_id", "created_by")
SELECT $4, due."owner_id", due."account_id",
       CASE WHEN due."transfer_account_id" IS NULL THEN 'expense' ELSE 'transfer' END,
       $5::bigint, due."transfer_account_id",
       CASE WHEN due."transfer_account_id" IS NULL THEN NULL ELSE $5::bigint END,
       due."category_id", $6, due."name", due."public", due."id", $7
FROM due
RETURNING "id" AS "id: TransactionId"
