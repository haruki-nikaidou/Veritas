WITH freed AS (
    UPDATE "bookkeeping"."account" SET "institution_id" = NULL WHERE "institution_id" = $1
)
DELETE FROM "bookkeeping"."institution" WHERE "id" = $1
