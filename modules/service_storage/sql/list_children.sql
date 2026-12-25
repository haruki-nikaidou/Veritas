-- What the stored objects of member $1 in scope $2 hold directly under the
-- directory $3 (a key prefix: empty, or ending in `/`): one row for each
-- name that follows $3 in their keys, by name, for the names sorting after
-- $4; at most $5. A name is a directory when a key goes on below it, and
-- has the size and time of the object whose key ends at it; it can be both.
-- `~` sorts after every key character.
SELECT split_part("rest", '/', 1) AS "name!",
       bool_or(strpos("rest", '/') > 0) AS "directory!",
       max("size_bytes") FILTER (WHERE strpos("rest", '/') = 0) AS "size_bytes?",
       max("stored_at") FILTER (WHERE strpos("rest", '/') = 0) AS "stored_at?"
FROM (
    SELECT substr("key", char_length($3::text) + 1) AS "rest", "size_bytes", "stored_at"
    FROM "service_storage"."object"
    WHERE "member_id" = $1 AND "scope" = $2
      AND "key" >= $3 AND "key" < $3::text || '~'
      AND "stored_at" IS NOT NULL
) AS "under"
WHERE $4::text IS NULL OR split_part("rest", '/', 1) > $4
GROUP BY 1
ORDER BY 1
LIMIT $5
