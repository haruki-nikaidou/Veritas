SELECT
    t."info_hash" AS "info_hash!: InfoHash",
    t."name" AS "name!",
    t."title",
    t."category_id" AS "category_id: CategoryId",
    c."name" AS "category?",
    t."attributes" AS "attributes!: Json<Attributes>"
FROM "torrent"."torrent" AS t
LEFT JOIN "torrent"."category" AS c ON c."id" = t."category_id"
WHERE t."info_hash" = ANY($1)
