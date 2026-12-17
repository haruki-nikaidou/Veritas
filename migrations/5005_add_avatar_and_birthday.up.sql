-- `membership` module: a member's avatar and birthday, released as the
-- `picture`, `birthdate` and `age` claims by `connection`.
ALTER TABLE "membership"."member"
    -- An absolute `https` URL (`http` on a loopback host) of the member's
    -- picture; the application checks the scheme. NULL: no avatar.
    ADD COLUMN "avatar_url" text,
    -- A calendar date, no time zone. The application keeps it between
    -- 1900-01-01 and today. NULL: not given.
    ADD COLUMN "birthday"   date,
    ADD CONSTRAINT "member_avatar_url_length" CHECK (octet_length("avatar_url") BETWEEN 1 AND 2048),
    ADD CONSTRAINT "member_birthday_bounds" CHECK ("birthday" >= DATE '1900-01-01');

-- `connection` module: SAML attributes may carry the new claims.
ALTER TABLE "connection"."saml_attribute"
    DROP CONSTRAINT "saml_attribute_source_check",
    ADD CONSTRAINT "saml_attribute_source_check" CHECK ("source" IN (
        'sub', 'name', 'preferred_username', 'email', 'email_verified', 'locale', 'groups', 'roles',
        'picture', 'birthdate', 'age'));
