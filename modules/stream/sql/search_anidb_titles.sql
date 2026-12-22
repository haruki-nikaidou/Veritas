-- At most $2 anime with a title whose normalized form contains $1 (letters
-- and digits only), each once with its main title and one that matched: the
-- one with the shortest match first.
SELECT "hit"."aid" AS "aid!",
    COALESCE(
        (
            SELECT min("main"."title") FROM "stream"."anidb_title" AS "main"
            WHERE "main"."aid" = "hit"."aid" AND "main"."kind" = 'main'
        ),
        "hit"."matched"
    ) AS "name!",
    "hit"."matched" AS "matched!"
FROM (
    SELECT "aid", min("title") AS "matched", min(char_length("normalized")) AS "length"
    FROM "stream"."anidb_title"
    WHERE "normalized" LIKE '%' || $1::text || '%'
    GROUP BY "aid"
) AS "hit"
ORDER BY "hit"."length", "hit"."aid"
LIMIT $2
