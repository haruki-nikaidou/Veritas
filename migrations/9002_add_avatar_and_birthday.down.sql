DELETE FROM "connection"."saml_attribute"
WHERE "source" IN ('picture', 'birthdate', 'age');
ALTER TABLE "connection"."saml_attribute"
    DROP CONSTRAINT "saml_attribute_source_check",
    ADD CONSTRAINT "saml_attribute_source_check" CHECK ("source" IN (
        'sub', 'name', 'preferred_username', 'email', 'email_verified', 'locale', 'groups', 'roles'));

ALTER TABLE "membership"."member"
    DROP CONSTRAINT "member_birthday_bounds",
    DROP CONSTRAINT "member_avatar_url_length",
    DROP COLUMN "birthday",
    DROP COLUMN "avatar_url";
