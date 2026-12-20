-- A session's thinking level, and what a member's new sessions start with.

-- The thinking level, by rig's name; NULL: the model's own.
ALTER TABLE "home_agent"."session" ADD COLUMN "reasoning" text;
ALTER TABLE "home_agent"."session" ADD CONSTRAINT "session_reasoning"
    CHECK ("reasoning" IN ('off', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max'));

-- A member's defaults for new sessions: the model and thinking level they
-- last chose or used. No row: the default model at its own level.
CREATE TABLE "home_agent"."preference" (
    "member_id"  uuid      PRIMARY KEY REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- NULL: the default model of `@ai_agent/agent`; also once the model is deleted.
    "model_id"   uuid      REFERENCES "ai_agent"."model" ("id") ON DELETE SET NULL,
    -- NULL: the model's own.
    "reasoning"  text,
    "updated_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "preference_reasoning"
        CHECK ("reasoning" IN ('off', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max'))
);

CREATE INDEX "preference_model" ON "home_agent"."preference" ("model_id");
