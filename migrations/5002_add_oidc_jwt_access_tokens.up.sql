-- `connection` module: whether an OIDC client's access tokens are JWTs.
ALTER TABLE "connection"."oidc_client"
    -- true: the access tokens whose audience is the application are JWTs
    -- (RFC 9068), which a resource server verifies itself; false: opaque.
    ADD COLUMN "jwt_access_tokens" boolean NOT NULL DEFAULT false;
