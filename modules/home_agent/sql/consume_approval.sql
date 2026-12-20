-- Use the earliest decided approval of `toolset.op` with exactly `args`
-- ($2, $3, $4) in session $1. A row locked by another consumer is skipped,
-- so one approval is used once.
UPDATE "home_agent"."approval"
SET "state" = 'used'
WHERE "id" = (
    SELECT "id"
    FROM "home_agent"."approval"
    WHERE "session_id" = $1 AND "toolset" = $2 AND "op" = $3 AND "args" = $4
        AND "state" = 'approved'
    ORDER BY "decided_at"
    LIMIT 1
    FOR UPDATE SKIP LOCKED
)
