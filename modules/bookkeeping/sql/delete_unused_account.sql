DELETE FROM "bookkeeping"."account" a
WHERE a."id" = $1
  AND NOT EXISTS (
      SELECT 1 FROM "bookkeeping"."transaction" t
      WHERE t."account_id" = a."id" OR t."transfer_account_id" = a."id"
  )
