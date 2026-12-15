-- `torrent` module: what Veritas keeps about the torrents of its qBittorrent.
CREATE SCHEMA IF NOT EXISTS "torrent";

-- The categories members file torrents under. Not qBittorrent's categories.
CREATE TABLE "torrent"."category" (
    "id"         uuid      PRIMARY KEY,
    -- Trimmed, 1 to 64 characters.
    "name"       text      NOT NULL,
    -- UTC.
    "created_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "category_name_length" CHECK (char_length("name") BETWEEN 1 AND 64)
);

-- One category per name, whatever its case.
CREATE UNIQUE INDEX "category_name_key" ON "torrent"."category" (lower("name"));

-- One row per torrent the agent has reported, with the metadata members gave it.
CREATE TABLE "torrent"."torrent" (
    -- qBittorrent's torrent ID.
    "info_hash"     text      PRIMARY KEY,
    -- The torrent's name in qBittorrent, as last reported.
    "name"          text      NOT NULL,
    -- NULL: no title given.
    "title"         text,
    -- NULL: uncategorized.
    "category_id"   uuid      REFERENCES "torrent"."category" ("id") ON DELETE SET NULL,
    -- A JSON object of string values.
    "attributes"    jsonb     NOT NULL DEFAULT '{}',
    -- UTC.
    "first_seen_at" timestamp NOT NULL DEFAULT (now() AT TIME ZONE 'UTC'),
    CONSTRAINT "torrent_info_hash_format" CHECK ("info_hash" ~ '^[0-9a-f]{40}$'),
    CONSTRAINT "torrent_title_not_empty" CHECK ("title" <> ''),
    CONSTRAINT "torrent_attributes_object" CHECK (jsonb_typeof("attributes") = 'object')
);

-- A category's torrents: its rename and its delete reindex them.
CREATE INDEX "torrent_category_id_idx" ON "torrent"."torrent" ("category_id");
