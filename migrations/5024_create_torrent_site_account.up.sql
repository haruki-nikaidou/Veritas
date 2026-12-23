-- The family's account at a private site (a tracker, which may also offer
-- subtitles): what signs Veritas in there. At most one per site.
CREATE TABLE "torrent"."site_account" (
    -- The site, by the key the application knows it by.
    "site"             text      PRIMARY KEY,
    -- What signs in, encrypted and bound to "site". For `u2`: the value of
    -- the cookie `nexusphp_u2`.
    "secret_encrypted" bytea     NOT NULL,
    "created_at"       timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    -- When the secret was last set; a session in memory is of this moment.
    "updated_at"       timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "site_account_site" CHECK ("site" IN ('u2'))
);
