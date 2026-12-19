-- Names were unique per institution: number the ones an owner has twice,
-- so they are unique per owner again.
UPDATE "bookkeeping"."account" a
SET "name" = left(a."name", 64 - char_length(d."suffix")) || d."suffix"
FROM (
    SELECT "id",
           ' (' || row_number() OVER (PARTITION BY "owner_id", lower("name") ORDER BY "id") || ')' AS "suffix",
           row_number() OVER (PARTITION BY "owner_id", lower("name") ORDER BY "id") AS "position"
    FROM "bookkeeping"."account"
) d
WHERE a."id" = d."id" AND d."position" > 1;

DROP INDEX "bookkeeping"."account_owner_institution_name_key";
CREATE UNIQUE INDEX "account_owner_name_key" ON "bookkeeping"."account" ("owner_id", lower("name"));

ALTER TABLE "bookkeeping"."account"
    DROP CONSTRAINT "account_institution",
    DROP COLUMN "institution_id";

DROP TABLE "bookkeeping"."institution";
