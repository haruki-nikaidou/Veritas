-- The terms of an account that pays interest on what it holds: a term
-- deposit, a notice deposit or a bond held to maturity. The account (of
-- kind `investment`) holds the principal; an investment account without a
-- row here is kept by hand.
CREATE TABLE "bookkeeping"."investment" (
    "account_id"        uuid          PRIMARY KEY,
    -- The account's owner, pinned by the foreign keys.
    "owner_id"          uuid          NOT NULL,
    -- `term_deposit`, `notice_deposit` or `bond`.
    "kind"              text          NOT NULL,
    -- Percent a year, simple interest: 0.25 is 0.25%.
    "rate"              numeric(9, 6) NOT NULL,
    -- The day interest counts from.
    "opened_on"         date          NOT NULL,
    -- The day money comes back. A term deposit or a bond: its maturity. A
    -- notice deposit: the withdrawal its pending notice asks for; NULL: no
    -- notice is pending.
    "payout_on"         date,
    -- Notice deposits only: the principal the pending withdrawal takes, in
    -- the account currency's minor unit. NULL: everything.
    "payout_amount"     bigint,
    -- Notice deposits only: days from `opened_on` before a withdrawal.
    "min_hold_days"     smallint      NOT NULL DEFAULT 0,
    -- Notice deposits only: days from giving notice to the withdrawal.
    "notice_days"       smallint      NOT NULL DEFAULT 0,
    -- The account of the same owner payouts go to. NULL: chosen when one is
    -- recorded.
    "payout_account_id" uuid,
    -- The income category of its interest. NULL: uncategorized.
    "category_id"       uuid,
    -- Always `income`: pins the category's kind through the foreign key.
    "category_kind"     text          NOT NULL DEFAULT 'income',
    -- Term deposits and bonds only: whether the payout is recorded on
    -- `payout_on` without a member. It then needs a payout account.
    "auto_record"       boolean       NOT NULL DEFAULT false,
    -- The day everything was paid out. NULL: open.
    "closed_on"         date,
    -- UTC.
    "created_at"        timestamp     NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "investment_kind" CHECK ("kind" IN ('term_deposit', 'notice_deposit', 'bond')),
    CONSTRAINT "investment_rate_range" CHECK ("rate" BETWEEN 0 AND 100),
    CONSTRAINT "investment_days_range" CHECK ("min_hold_days" BETWEEN 0 AND 3660 AND "notice_days" BETWEEN 0 AND 3660),
    CONSTRAINT "investment_term" CHECK (
        "kind" = 'notice_deposit'
        OR ("payout_on" IS NOT NULL AND "payout_on" > "opened_on" AND "payout_amount" IS NULL
            AND "min_hold_days" = 0 AND "notice_days" = 0)
    ),
    CONSTRAINT "investment_notice" CHECK (
        "kind" <> 'notice_deposit'
        OR (NOT "auto_record"
            AND ("payout_on" IS NULL OR "payout_on" >= "opened_on")
            AND ("payout_amount" IS NULL OR ("payout_on" IS NOT NULL AND "payout_amount" > 0)))
    ),
    CONSTRAINT "investment_payout_account_other" CHECK ("payout_account_id" <> "account_id"),
    CONSTRAINT "investment_category_kind" CHECK ("category_kind" = 'income'),
    CONSTRAINT "investment_account" FOREIGN KEY ("account_id", "owner_id")
        REFERENCES "bookkeeping"."account" ("id", "owner_id") ON DELETE CASCADE,
    CONSTRAINT "investment_payout_account" FOREIGN KEY ("payout_account_id", "owner_id")
        REFERENCES "bookkeeping"."account" ("id", "owner_id") ON DELETE SET NULL ("payout_account_id"),
    CONSTRAINT "investment_category" FOREIGN KEY ("category_id", "category_kind")
        REFERENCES "bookkeeping"."category" ("id", "kind") ON DELETE SET NULL ("category_id")
);

-- A member's investments.
CREATE INDEX "investment_owner_id_idx" ON "bookkeeping"."investment" ("owner_id");
-- Deleting an account unlinks the investments that pay out to it.
CREATE INDEX "investment_payout_account_id_idx" ON "bookkeeping"."investment" ("payout_account_id");
-- Deleting a category uncategorizes the investments' interest.
CREATE INDEX "investment_category_id_idx" ON "bookkeeping"."investment" ("category_id");
-- The coming payouts and the cron job's scan of due ones.
CREATE INDEX "investment_payout_on_idx" ON "bookkeeping"."investment" ("payout_on")
    WHERE "payout_on" IS NOT NULL AND "closed_on" IS NULL;
