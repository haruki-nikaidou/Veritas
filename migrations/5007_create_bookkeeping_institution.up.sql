-- Where a member holds accounts: a bank, a broker, an exchange. It groups
-- the member's accounts and has no balance of its own.
CREATE TABLE "bookkeeping"."institution" (
    "id"         uuid      PRIMARY KEY,
    -- The member's personal data: purging the member deletes it.
    "owner_id"   uuid      NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- Trimmed, 1 to 64 characters.
    "name"       text      NOT NULL,
    -- UTC.
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "institution_name_length" CHECK (char_length("name") BETWEEN 1 AND 64),
    -- The target of the foreign key that pins an account to the institution's owner.
    CONSTRAINT "institution_id_owner_unique" UNIQUE ("id", "owner_id")
);

-- One institution name per owner, whatever its case.
CREATE UNIQUE INDEX "institution_owner_name_key" ON "bookkeeping"."institution" ("owner_id", lower("name"));

-- NULL: held at no institution (a wallet). Deleting an institution first
-- takes its accounts out of it; a purged member's accounts go with it in
-- the same statement, which the check at its end allows.
ALTER TABLE "bookkeeping"."account"
    ADD COLUMN "institution_id" uuid,
    ADD CONSTRAINT "account_institution" FOREIGN KEY ("institution_id", "owner_id")
        REFERENCES "bookkeeping"."institution" ("id", "owner_id");

-- An institution's accounts: deleting it takes them out of it.
CREATE INDEX "account_institution_id_idx" ON "bookkeeping"."account" ("institution_id");

-- One account name per owner and institution, whatever its case; the
-- accounts at no institution count as one more.
DROP INDEX "bookkeeping"."account_owner_name_key";
CREATE UNIQUE INDEX "account_owner_institution_name_key" ON "bookkeeping"."account"
    ("owner_id", COALESCE("institution_id", '00000000-0000-0000-0000-000000000000'::uuid), lower("name"));
