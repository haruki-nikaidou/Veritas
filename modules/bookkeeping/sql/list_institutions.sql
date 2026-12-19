SELECT "id" AS "id: InstitutionId", "owner_id" AS "owner_id: MemberId", "name", "created_at"
FROM "bookkeeping"."institution"
WHERE ($1::uuid IS NULL OR "owner_id" = $1)
ORDER BY "owner_id", lower("name")
