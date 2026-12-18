INSERT INTO "bookkeeping"."category" ("id", "kind", "parent_id", "level", "parent_level", "name", "icon")
SELECT $1, p."kind", p."id", 2, 1, $3, $4
FROM "bookkeeping"."category" p
WHERE p."id" = $2 AND p."parent_id" IS NULL
RETURNING "id" AS "id: CategoryId", "kind" AS "kind: CategoryKind",
          "parent_id" AS "parent_id: CategoryId", "level", "name", "icon", "created_at"
