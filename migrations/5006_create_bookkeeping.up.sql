-- `bookkeeping` module: the family's accounts, transactions, categories and
-- recurring payments.
CREATE SCHEMA IF NOT EXISTS "bookkeeping";

-- The currencies accounts are held in. Exactly one is the base, which
-- converted totals are shown in, once any currency exists.
CREATE TABLE "bookkeeping"."currency" (
    -- ISO 4217 code.
    "code"       text            PRIMARY KEY,
    -- Decimal places of the minor unit amounts are stored in: 2 for USD, 0 for JPY.
    "exponent"   smallint        NOT NULL,
    -- What one unit of this currency is worth in base-currency units. 1 for the base.
    "rate"       numeric(24, 12) NOT NULL,
    "is_base"    boolean         NOT NULL DEFAULT false,
    -- UTC. When the rate last changed.
    "updated_at" timestamp       NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "currency_code_format" CHECK ("code" ~ '^[A-Z]{3}$'),
    CONSTRAINT "currency_exponent_range" CHECK ("exponent" BETWEEN 0 AND 4),
    CONSTRAINT "currency_rate_positive" CHECK ("rate" > 0),
    CONSTRAINT "currency_base_rate" CHECK (NOT "is_base" OR "rate" = 1)
);

-- At most one base currency.
CREATE UNIQUE INDEX "currency_one_base" ON "bookkeeping"."currency" ("is_base") WHERE "is_base";

-- Family-wide categories, two levels: top-level ones and their children.
-- Expense and income categories form separate trees.
CREATE TABLE "bookkeeping"."category" (
    "id"           uuid      PRIMARY KEY,
    -- `expense` or `income`. A child has its parent's.
    "kind"         text      NOT NULL,
    -- NULL: a top-level category.
    "parent_id"    uuid,
    -- 1 for a top-level category, 2 for one under it.
    "level"        smallint  NOT NULL,
    -- 1 whenever `parent_id` is set, else NULL: pins the parent to the top level.
    "parent_level" smallint,
    -- Trimmed, 1 to 64 characters.
    "name"         text      NOT NULL,
    -- An Iconify icon name, `prefix:name`.
    "icon"         text      NOT NULL,
    -- UTC.
    "created_at"   timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "category_kind" CHECK ("kind" IN ('expense', 'income')),
    CONSTRAINT "category_level" CHECK (
        ("parent_id" IS NULL AND "level" = 1 AND "parent_level" IS NULL)
        OR ("parent_id" IS NOT NULL AND "level" = 2 AND "parent_level" = 1)
    ),
    CONSTRAINT "category_name_length" CHECK (char_length("name") BETWEEN 1 AND 64),
    CONSTRAINT "category_icon_format" CHECK (
        char_length("icon") <= 64 AND "icon" ~ '^[a-z0-9]+(-[a-z0-9]+)*:[a-z0-9]+(-[a-z0-9]+)*$'
    ),
    CONSTRAINT "category_id_kind_unique" UNIQUE ("id", "kind"),
    CONSTRAINT "category_id_kind_level_unique" UNIQUE ("id", "kind", "level"),
    CONSTRAINT "category_parent" FOREIGN KEY ("parent_id", "kind", "parent_level")
        REFERENCES "bookkeeping"."category" ("id", "kind", "level") ON DELETE RESTRICT
);

-- One name per parent and kind, whatever its case.
CREATE UNIQUE INDEX "category_sibling_name_key" ON "bookkeeping"."category"
    ("kind", COALESCE("parent_id", '00000000-0000-0000-0000-000000000000'::uuid), lower("name"));

-- A category's children: deleting it checks them.
CREATE INDEX "category_parent_id_idx" ON "bookkeeping"."category" ("parent_id");

-- A member's account: a wallet, bank account, card and so on. Its owner and
-- currency never change.
CREATE TABLE "bookkeeping"."account" (
    "id"              uuid      PRIMARY KEY,
    -- The member's personal data: purging the member deletes the account.
    "owner_id"        uuid      NOT NULL REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- Trimmed, 1 to 64 characters.
    "name"            text      NOT NULL,
    "kind"            text      NOT NULL,
    "currency"        text      NOT NULL REFERENCES "bookkeeping"."currency" ("code") ON DELETE RESTRICT,
    -- In the currency's minor unit; may be negative (a card's debt).
    "opening_balance" bigint    NOT NULL DEFAULT 0,
    -- At most 2000 characters.
    "note"            text      NOT NULL DEFAULT '',
    -- UTC. NULL: in use.
    "archived_at"     timestamp,
    -- UTC.
    "created_at"      timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "account_kind" CHECK ("kind" IN ('cash', 'bank', 'credit_card', 'e_money', 'investment', 'other')),
    CONSTRAINT "account_name_length" CHECK (char_length("name") BETWEEN 1 AND 64),
    CONSTRAINT "account_note_length" CHECK (char_length("note") <= 2000),
    -- The target of the foreign keys that pin a row to the account's owner.
    CONSTRAINT "account_id_owner_unique" UNIQUE ("id", "owner_id")
);

-- One account name per owner, whatever its case.
CREATE UNIQUE INDEX "account_owner_name_key" ON "bookkeeping"."account" ("owner_id", lower("name"));

-- A currency's accounts: deleting the currency checks them.
CREATE INDEX "account_currency_idx" ON "bookkeeping"."account" ("currency");

-- A bill or subscription that comes due on a schedule.
CREATE TABLE "bookkeeping"."recurring_payment" (
    "id"                  uuid      PRIMARY KEY,
    -- The account's owner, pinned by the foreign keys.
    "owner_id"            uuid      NOT NULL,
    -- The account it is paid from.
    "account_id"          uuid      NOT NULL,
    -- `bill` or `subscription`.
    "kind"                text      NOT NULL,
    -- Trimmed, 1 to 64 characters. The payee of the transactions it records.
    "name"                text      NOT NULL,
    -- Subscriptions only: a key of the web app's platform list.
    -- NULL: a bill, or a platform not on the list.
    "platform"            text,
    -- In the account currency's minor unit. NULL: it varies, entered each time.
    "amount"              bigint,
    -- Set: paying it is a transfer to this account of the same owner (paying
    -- off a card). NULL: paying it is an expense.
    "transfer_account_id" uuid,
    -- NULL: uncategorized. Always NULL with a transfer target.
    "category_id"         uuid,
    -- Always `expense`: pins the category's kind through the foreign key.
    "category_kind"       text      NOT NULL DEFAULT 'expense',
    -- Whether its payments are public transactions, which every member sees.
    "public"              boolean   NOT NULL DEFAULT false,
    -- Whether each occurrence is recorded on its due date without a member.
    "auto_record"         boolean   NOT NULL DEFAULT false,
    -- `day`, `week`, `month` or `year`.
    "interval_unit"       text      NOT NULL,
    -- Due every `interval_count` units.
    "interval_count"      smallint  NOT NULL,
    -- The anchor every due date is counted from.
    "start_on"            date      NOT NULL,
    -- The last day an occurrence may fall on. NULL: no end.
    "end_on"              date,
    -- The first occurrence not yet recorded or skipped. NULL: ended.
    "next_due_on"         date,
    -- At most 2000 characters.
    "note"                text      NOT NULL DEFAULT '',
    -- UTC.
    "created_at"          timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "recurring_payment_kind" CHECK ("kind" IN ('bill', 'subscription')),
    CONSTRAINT "recurring_payment_name_length" CHECK (char_length("name") BETWEEN 1 AND 64),
    CONSTRAINT "recurring_payment_platform" CHECK (
        "platform" IS NULL OR ("kind" = 'subscription' AND "platform" ~ '^[a-z0-9][a-z0-9_-]{0,31}$')
    ),
    CONSTRAINT "recurring_payment_amount_positive" CHECK ("amount" IS NULL OR "amount" > 0),
    CONSTRAINT "recurring_payment_auto_fixed" CHECK (NOT "auto_record" OR "amount" IS NOT NULL),
    CONSTRAINT "recurring_payment_transfer" CHECK (
        "transfer_account_id" IS NULL
        OR ("transfer_account_id" <> "account_id" AND "category_id" IS NULL AND NOT "public")
    ),
    CONSTRAINT "recurring_payment_category_kind" CHECK ("category_kind" = 'expense'),
    CONSTRAINT "recurring_payment_interval_unit" CHECK ("interval_unit" IN ('day', 'week', 'month', 'year')),
    CONSTRAINT "recurring_payment_interval_count" CHECK ("interval_count" BETWEEN 1 AND 366),
    CONSTRAINT "recurring_payment_end" CHECK ("end_on" IS NULL OR "end_on" >= "start_on"),
    CONSTRAINT "recurring_payment_next_due" CHECK (
        "next_due_on" IS NULL OR ("next_due_on" >= "start_on" AND ("end_on" IS NULL OR "next_due_on" <= "end_on"))
    ),
    CONSTRAINT "recurring_payment_note_length" CHECK (char_length("note") <= 2000),
    CONSTRAINT "recurring_payment_account" FOREIGN KEY ("account_id", "owner_id")
        REFERENCES "bookkeeping"."account" ("id", "owner_id") ON DELETE CASCADE,
    CONSTRAINT "recurring_payment_transfer_account" FOREIGN KEY ("transfer_account_id", "owner_id")
        REFERENCES "bookkeeping"."account" ("id", "owner_id") ON DELETE CASCADE,
    CONSTRAINT "recurring_payment_category" FOREIGN KEY ("category_id", "category_kind")
        REFERENCES "bookkeeping"."category" ("id", "kind") ON DELETE SET NULL ("category_id")
);

-- A member's payments.
CREATE INDEX "recurring_payment_owner_id_idx" ON "bookkeeping"."recurring_payment" ("owner_id");
-- Deleting an account deletes its payments.
CREATE INDEX "recurring_payment_account_id_idx" ON "bookkeeping"."recurring_payment" ("account_id");
CREATE INDEX "recurring_payment_transfer_account_id_idx" ON "bookkeeping"."recurring_payment" ("transfer_account_id");
-- Deleting a category uncategorizes its payments.
CREATE INDEX "recurring_payment_category_id_idx" ON "bookkeeping"."recurring_payment" ("category_id");
-- The incoming bills and the cron job's scan of due payments.
CREATE INDEX "recurring_payment_next_due_on_idx" ON "bookkeeping"."recurring_payment" ("next_due_on")
    WHERE "next_due_on" IS NOT NULL;

-- One row per expense, income or transfer.
CREATE TABLE "bookkeeping"."transaction" (
    "id"                   uuid      PRIMARY KEY,
    -- The account's owner, pinned by the foreign keys.
    "owner_id"             uuid      NOT NULL,
    "account_id"           uuid      NOT NULL,
    -- `expense`, `income` or `transfer`.
    "kind"                 text      NOT NULL,
    -- In the account currency's minor unit, positive: the kind gives the sign.
    "amount"               bigint    NOT NULL,
    -- Transfers only: the account of the same owner the money arrives in.
    "transfer_account_id"  uuid,
    -- Transfers only: what arrives, in the minor unit of that account's currency.
    "transfer_amount"      bigint,
    -- NULL: uncategorized. Never set on a transfer.
    "category_id"          uuid,
    -- The calendar day it happened.
    "occurred_on"          date      NOT NULL,
    -- Trimmed, at most 128 characters.
    "payee"                text      NOT NULL DEFAULT '',
    -- At most 2000 characters.
    "note"                 text      NOT NULL DEFAULT '',
    -- Whether every member sees it, without its account. Never on a transfer.
    "public"               boolean   NOT NULL DEFAULT false,
    -- The recurring payment that recorded it. NULL: entered by hand, or the payment was deleted.
    "recurring_payment_id" uuid      REFERENCES "bookkeeping"."recurring_payment" ("id") ON DELETE SET NULL,
    -- NULL: recorded automatically, or by a purged member.
    "created_by"           uuid      REFERENCES "membership"."member" ("id") ON DELETE SET NULL,
    -- UTC.
    "created_at"           timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "transaction_kind" CHECK ("kind" IN ('expense', 'income', 'transfer')),
    CONSTRAINT "transaction_amount_positive" CHECK ("amount" > 0),
    CONSTRAINT "transaction_transfer" CHECK (
        ("kind" = 'transfer' AND "transfer_account_id" IS NOT NULL AND "transfer_account_id" <> "account_id"
            AND "transfer_amount" IS NOT NULL AND "transfer_amount" > 0
            AND "category_id" IS NULL AND NOT "public")
        OR ("kind" <> 'transfer' AND "transfer_account_id" IS NULL AND "transfer_amount" IS NULL)
    ),
    CONSTRAINT "transaction_payee_length" CHECK (char_length("payee") <= 128),
    CONSTRAINT "transaction_note_length" CHECK (char_length("note") <= 2000),
    CONSTRAINT "transaction_account" FOREIGN KEY ("account_id", "owner_id")
        REFERENCES "bookkeeping"."account" ("id", "owner_id") ON DELETE CASCADE,
    CONSTRAINT "transaction_transfer_account" FOREIGN KEY ("transfer_account_id", "owner_id")
        REFERENCES "bookkeeping"."account" ("id", "owner_id") ON DELETE CASCADE,
    -- Pins the category to the transaction's kind: an expense category for an
    -- expense, an income one for an income.
    CONSTRAINT "transaction_category" FOREIGN KEY ("category_id", "kind")
        REFERENCES "bookkeeping"."category" ("id", "kind") ON DELETE SET NULL ("category_id")
);

-- A member's transactions, newest first.
CREATE INDEX "transaction_owner_day_idx" ON "bookkeeping"."transaction" ("owner_id", "occurred_on" DESC, "id" DESC);
-- An account's transactions, newest first; deleting the account deletes them.
CREATE INDEX "transaction_account_day_idx" ON "bookkeeping"."transaction" ("account_id", "occurred_on" DESC, "id" DESC);
-- The family's public transactions, newest first.
CREATE INDEX "transaction_public_day_idx" ON "bookkeeping"."transaction" ("occurred_on" DESC, "id" DESC) WHERE "public";
-- Transfers into an account: its balance and its delete.
CREATE INDEX "transaction_transfer_account_id_idx" ON "bookkeeping"."transaction" ("transfer_account_id");
-- Deleting a category uncategorizes its transactions.
CREATE INDEX "transaction_category_id_idx" ON "bookkeeping"."transaction" ("category_id");
-- Deleting a recurring payment unlinks its transactions.
CREATE INDEX "transaction_recurring_payment_id_idx" ON "bookkeeping"."transaction" ("recurring_payment_id");
-- Purging a member unlinks what they recorded.
CREATE INDEX "transaction_created_by_idx" ON "bookkeeping"."transaction" ("created_by");

-- A link that shows one account or one transaction to any signed-in member
-- holding `bookkeeping.base`. Deleting the link revokes it.
CREATE TABLE "bookkeeping"."share_link" (
    "id"             uuid      PRIMARY KEY,
    -- 32 random hex digits. Kept readable so the link can be shown again.
    "token"          text      NOT NULL,
    -- Exactly one of `account_id` and `transaction_id` is set: what it shows.
    "account_id"     uuid      REFERENCES "bookkeeping"."account" ("id") ON DELETE CASCADE,
    "transaction_id" uuid      REFERENCES "bookkeeping"."transaction" ("id") ON DELETE CASCADE,
    -- NULL: a purged member.
    "created_by"     uuid      REFERENCES "membership"."member" ("id") ON DELETE SET NULL,
    -- UTC. NULL: never expires.
    "expires_at"     timestamp,
    -- UTC.
    "created_at"     timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "share_link_token_unique" UNIQUE ("token"),
    CONSTRAINT "share_link_token_format" CHECK ("token" ~ '^[0-9a-f]{32}$'),
    CONSTRAINT "share_link_one_target" CHECK (num_nonnulls("account_id", "transaction_id") = 1)
);

-- A target's links: listing them and deleting the target.
CREATE INDEX "share_link_account_id_idx" ON "bookkeeping"."share_link" ("account_id");
CREATE INDEX "share_link_transaction_id_idx" ON "bookkeeping"."share_link" ("transaction_id");
-- Purging a member unlinks the links they made.
CREATE INDEX "share_link_created_by_idx" ON "bookkeeping"."share_link" ("created_by");
