-- `ai_agent` module: shared LLM providers, per-member budgets and usage,
-- skills and the memory backend.
CREATE SCHEMA IF NOT EXISTS "ai_agent";

-- An LLM provider account the operator holds. One account per vendor.
CREATE TABLE "ai_agent"."provider" (
    "id"                uuid      PRIMARY KEY,
    -- Rig's vendor name, e.g. `anthropic`, `openrouter`.
    "vendor"            text      NOT NULL,
    -- NULL: the vendor's own API URL.
    "base_url"          text,
    -- XChaCha20-Poly1305 under `MAILER_SECRET_KEY`, bound to the ID.
    "api_key_encrypted" bytea     NOT NULL,
    "created_at"        timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    "updated_at"        timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "provider_vendor_unique" UNIQUE ("vendor"),
    CONSTRAINT "provider_vendor_not_empty" CHECK ("vendor" <> '')
);

-- A model members may use through a provider, with its prices.
CREATE TABLE "ai_agent"."model" (
    "id"                 uuid      PRIMARY KEY,
    "provider_id"        uuid      NOT NULL REFERENCES "ai_agent"."provider" ("id") ON DELETE CASCADE,
    -- The vendor's model ID.
    "model"              text      NOT NULL,
    "display_name"       text      NOT NULL,
    "enabled"            boolean   NOT NULL DEFAULT true,
    -- Prices in micro-USD per million tokens. `input_price` applies to the
    -- input tokens that are neither cache reads nor cache writes.
    "input_price"        bigint    NOT NULL,
    "output_price"       bigint    NOT NULL,
    "cached_input_price" bigint    NOT NULL,
    "cache_write_price"  bigint    NOT NULL,
    "created_at"         timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    "updated_at"         timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "model_provider_model_unique" UNIQUE ("provider_id", "model"),
    CONSTRAINT "model_model_not_empty" CHECK ("model" <> ''),
    CONSTRAINT "model_prices_not_negative" CHECK (
        "input_price" >= 0 AND "output_price" >= 0
        AND "cached_input_price" >= 0 AND "cache_write_price" >= 0
    )
);

-- A member's own monthly budget; without a row the default budget applies.
CREATE TABLE "ai_agent"."member_budget" (
    "member_id"         uuid      PRIMARY KEY REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- Micro-USD per calendar month (UTC).
    "monthly_micro_usd" bigint    NOT NULL,
    "updated_at"        timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "member_budget_not_negative" CHECK ("monthly_micro_usd" >= 0)
);

-- One row per member, hour, provider and model with usage; never a zero row.
CREATE TABLE "ai_agent"."usage_hourly" (
    "member_id"                   uuid      NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- Start of the hour, UTC.
    "hour"                        timestamp NOT NULL,
    -- `provider.vendor` when called; kept after the provider is deleted.
    "provider"                    text      NOT NULL,
    -- `model.model` when called.
    "model"                       text      NOT NULL,
    "requests"                    bigint    NOT NULL,
    -- Includes cached and cache-creation input.
    "input_tokens"                bigint    NOT NULL,
    "cached_input_tokens"         bigint    NOT NULL,
    "cache_creation_input_tokens" bigint    NOT NULL,
    -- Includes reasoning.
    "output_tokens"               bigint    NOT NULL,
    "reasoning_tokens"            bigint    NOT NULL,
    -- Priced when the call was made.
    "cost_nano_usd"               bigint    NOT NULL,
    PRIMARY KEY ("member_id", "hour", "provider", "model"),
    CONSTRAINT "usage_hourly_on_the_hour" CHECK (date_trunc('hour', "hour") = "hour"),
    CONSTRAINT "usage_hourly_not_zero" CHECK ("requests" > 0)
);

CREATE INDEX "usage_hourly_hour" ON "ai_agent"."usage_hourly" ("hour");

-- The model calls already counted, so a redelivered usage event counts once.
CREATE TABLE "ai_agent"."usage_receipt" (
    "call_id"     uuid      PRIMARY KEY,
    "recorded_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC')
);

CREATE INDEX "usage_receipt_recorded_at" ON "ai_agent"."usage_receipt" ("recorded_at");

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

-- The Hindsight server memories go to; at most one row. No row: memory is off.
CREATE TABLE "ai_agent"."memory_backend" (
    "id"                smallint  PRIMARY KEY DEFAULT 1,
    "base_url"          text      NOT NULL,
    -- NULL: a Hindsight without authentication. Encrypted as `provider`'s.
    "api_key_encrypted" bytea,
    -- Each member's bank is `<bank_prefix>-<member ID>`.
    "bank_prefix"       text      NOT NULL,
    "updated_at"        timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "memory_backend_single_row" CHECK ("id" = 1)
);
