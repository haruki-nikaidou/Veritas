-- Instructions an agent may load by name.
CREATE TABLE "ai_agent"."skill" (
    "id"          uuid      PRIMARY KEY,
    "name"        text      NOT NULL,
    "description" text      NOT NULL,
    "body"        text      NOT NULL,
    "enabled"     boolean   NOT NULL DEFAULT true,
    "created_at"  timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    "updated_at"  timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "skill_name_unique" UNIQUE ("name"),
    CONSTRAINT "skill_name_format" CHECK (
        "name" ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND char_length("name") <= 64
    )
);
