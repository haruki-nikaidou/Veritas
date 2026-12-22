-- At most $3 titles of which the name, the original name, the category, a
-- tag or an alias from the provider matches the `ILIKE` pattern $1: those
-- whose name matches $2 first, then by name.
SELECT "title"."id" AS "id: TitleId"
FROM "stream"."title"
LEFT JOIN "stream"."title_source" ON "title_source"."title_id" = "title"."id"
WHERE "title"."name" ILIKE $1
    OR "title"."original_name" ILIKE $1
    OR "title"."category" ILIKE $1
    OR EXISTS (
        SELECT FROM unnest("title"."tags") AS "given" ("tag") WHERE "given"."tag" ILIKE $1
    )
    OR EXISTS (
        SELECT FROM unnest("title_source"."aliases") AS "given" ("alias") WHERE "given"."alias" ILIKE $1
    )
ORDER BY ("title"."name" ILIKE $2) DESC, lower("title"."name")
LIMIT $3
