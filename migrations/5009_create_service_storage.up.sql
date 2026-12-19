CREATE SCHEMA IF NOT EXISTS "service_storage";

-- The S3-compatible bucket; at most one row. No row: nothing can be stored.
CREATE TABLE "service_storage"."backend" (
    "id"                          smallint  PRIMARY KEY DEFAULT 1,
    -- The S3 API URL, http or https, without the bucket and without a trailing `/`.
    "endpoint"                    text      NOT NULL,
    "region"                      text      NOT NULL,
    "bucket"                      text      NOT NULL,
    -- true: `<endpoint>/<bucket>/<key>`; false: `<bucket>.<endpoint host>/<key>`.
    "path_style"                  boolean   NOT NULL,
    "access_key_id"               text      NOT NULL,
    -- XChaCha20-Poly1305 under `MAILER_SECRET_KEY`.
    "secret_access_key_encrypted" bytea     NOT NULL,
    "updated_at"                  timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "backend_single_row" CHECK ("id" = 1)
);

-- A member's own limit; without a row the default limit applies.
CREATE TABLE "service_storage"."member_quota" (
    "member_id"   uuid      PRIMARY KEY REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    "limit_bytes" bigint    NOT NULL,
    "updated_at"  timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "member_quota_not_negative" CHECK ("limit_bytes" >= 0)
);

-- The bytes charged to a member: the sum of its objects' sizes, kept in one
-- row so a write checks the limit without summing. No row: never stored.
CREATE TABLE "service_storage"."member_usage" (
    "member_id" uuid   PRIMARY KEY REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    "bytes"     bigint NOT NULL,
    CONSTRAINT "member_usage_not_negative" CHECK ("bytes" >= 0)
);

-- An object a service keeps for a member, at `<member_id>/<scope>/<key>` in
-- the bucket. Never rewritten.
CREATE TABLE "service_storage"."object" (
    "member_id"  uuid      NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- The area of the service that keeps it, e.g. `ai_agent`.
    "scope"      text      NOT NULL,
    -- Bytewise order, so a key prefix is a range of the primary key.
    "key"        text      COLLATE "C" NOT NULL,
    "size_bytes" bigint    NOT NULL,
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    -- NULL: the upload is in flight or died: charged, not readable.
    "stored_at"  timestamp,
    PRIMARY KEY ("member_id", "scope", "key"),
    CONSTRAINT "object_scope_format" CHECK ("scope" ~ '^[a-z][a-z0-9_]{0,31}$'),
    CONSTRAINT "object_key_length" CHECK (octet_length("key") BETWEEN 1 AND 512),
    CONSTRAINT "object_size_not_negative" CHECK ("size_bytes" >= 0)
);

-- The hourly job's scan for uploads that never finished.
CREATE INDEX "object_unfinished" ON "service_storage"."object" ("created_at") WHERE "stored_at" IS NULL;
