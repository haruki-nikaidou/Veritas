-- Set member $1's preferences to model $2 and thinking level $3 at $4,
-- replacing the ones already there.
INSERT INTO "home_agent"."preference" ("member_id", "model_id", "reasoning", "updated_at")
VALUES ($1, $2, $3, $4)
ON CONFLICT ("member_id") DO UPDATE
SET "model_id" = EXCLUDED."model_id",
    "reasoning" = EXCLUDED."reasoning",
    "updated_at" = EXCLUDED."updated_at"
RETURNING "member_id" AS "member_id: MemberId", "model_id",
    "reasoning" AS "reasoning: ReasoningLevel", "updated_at"
