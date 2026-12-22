-- What a title is about. Members see it; a manager writes it, and a matched
-- provider fills in the original name, the synopsis and the year.
ALTER TABLE "stream"."title"
    -- '' when unknown.
    ADD COLUMN "original_name" text NOT NULL DEFAULT '',
    ADD COLUMN "synopsis" text NOT NULL DEFAULT '',
    -- NULL when unknown.
    ADD COLUMN "year" integer,
    -- Free text the managers keep; '' for none.
    ADD COLUMN "category" text NOT NULL DEFAULT '',
    ADD COLUMN "tags" text[] NOT NULL DEFAULT '{}',
    -- The cover is the object `covers/<cover_id>` of the platform bucket; NULL without one.
    ADD COLUMN "cover_id" uuid,
    ADD COLUMN "cover_type" text,
    -- 'pending': the matching job has yet to look for it; 'matched': linked to
    -- a provider's entry, whose words are in "title_source"; 'unmatched': the
    -- job found no certain match; 'manual': a manager said there is none.
    ADD COLUMN "match_state" text NOT NULL DEFAULT 'pending',
    ADD CONSTRAINT "title_original_name_length" CHECK (char_length("original_name") <= 200),
    ADD CONSTRAINT "title_synopsis_length" CHECK (char_length("synopsis") <= 5000),
    ADD CONSTRAINT "title_year_range" CHECK ("year" BETWEEN 1870 AND 2200),
    ADD CONSTRAINT "title_category_length" CHECK (char_length("category") <= 40),
    ADD CONSTRAINT "title_tags_count" CHECK (cardinality("tags") <= 30),
    ADD CONSTRAINT "title_cover" CHECK (("cover_id" IS NULL) = ("cover_type" IS NULL)),
    ADD CONSTRAINT "title_cover_type" CHECK ("cover_type" IN ('image/jpeg', 'image/png', 'image/webp')),
    ADD CONSTRAINT "title_match_state" CHECK ("match_state" IN ('pending', 'matched', 'unmatched', 'manual'));
CREATE UNIQUE INDEX "title_cover_id" ON "stream"."title" ("cover_id") WHERE "cover_id" IS NOT NULL;
CREATE INDEX "title_pending" ON "stream"."title" ("created_at") WHERE "match_state" = 'pending';

-- What a provider said about a title; a row exists only while the title is linked to it.
CREATE TABLE "stream"."title_source" (
    "title_id" uuid PRIMARY KEY REFERENCES "stream"."title" ("id") ON DELETE CASCADE,
    "provider" text NOT NULL,
    -- AniDB: the anime's ID in decimal; TMDB: `movie/<id>` or `tv/<id>/<season>`.
    "reference" text NOT NULL,
    -- Other names of the work, which a search finds it by.
    "aliases" text[] NOT NULL DEFAULT '{}',
    -- Offered to managers; never written to the title by themselves.
    "suggested_category" text NOT NULL DEFAULT '',
    "suggested_tags" text[] NOT NULL DEFAULT '{}',
    -- [{"number","name"}]
    "episode_names" jsonb NOT NULL DEFAULT '[]',
    "fetched_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "title_source_provider" CHECK ("provider" IN ('anidb', 'tmdb')),
    CONSTRAINT "title_source_reference_length" CHECK (char_length("reference") BETWEEN 1 AND 64),
    CONSTRAINT "title_source_episode_names_array" CHECK (jsonb_typeof("episode_names") = 'array')
);

-- The metadata providers' settings. At most one row; without one both are off.
CREATE TABLE "stream"."metadata_api" (
    "id" smallint PRIMARY KEY DEFAULT 1,
    -- The name of the client registered at AniDB; '' turns AniDB off.
    "anidb_client" text NOT NULL DEFAULT '',
    "anidb_client_version" integer NOT NULL DEFAULT 1,
    -- TMDB's API read access token, sealed with the server's secret key; NULL turns TMDB off.
    "tmdb_token_encrypted" bytea,
    -- The language names and synopses are asked for in: a BCP 47 tag.
    "language" text NOT NULL DEFAULT 'en',
    -- UTC; the last attempt to download AniDB's title list, and the last one that succeeded.
    "anidb_titles_tried_at" timestamp,
    "anidb_titles_loaded_at" timestamp,
    "updated_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "metadata_api_single_row" CHECK ("id" = 1),
    CONSTRAINT "metadata_api_anidb_client_length" CHECK (char_length("anidb_client") <= 64),
    CONSTRAINT "metadata_api_anidb_client_version" CHECK ("anidb_client_version" >= 1),
    CONSTRAINT "metadata_api_language_format" CHECK ("language" ~ '^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$' AND char_length("language") <= 35)
);

-- AniDB's daily list of every anime's titles, which names are looked up in.
CREATE TABLE "stream"."anidb_title" (
    "aid" integer NOT NULL,
    "kind" text NOT NULL,
    "language" text NOT NULL,
    "title" text NOT NULL,
    -- The title in lower case, letters and digits only.
    "normalized" text NOT NULL,
    -- UTC; the load that last contained the row.
    "loaded_at" timestamp NOT NULL,
    PRIMARY KEY ("aid", "kind", "language", "title"),
    CONSTRAINT "anidb_title_kind" CHECK ("kind" IN ('main', 'official', 'synonym'))
);
CREATE INDEX "anidb_title_normalized" ON "stream"."anidb_title" ("normalized");
