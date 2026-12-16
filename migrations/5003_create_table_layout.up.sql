-- `torrent` module: how the torrent list shows for each member.
-- One row per member who saved a layout; without one, the web app's default.
CREATE TABLE "torrent"."table_layout" (
    "member_id" uuid   PRIMARY KEY REFERENCES "membership"."member" ("id") ON DELETE CASCADE,
    -- The column keys shown, in order. The web app names them.
    "columns"   text[] NOT NULL,
    -- A JSON object of widths in CSS pixels by column key; a column without
    -- one has the web app's default width.
    "widths"    jsonb  NOT NULL DEFAULT '{}',
    CONSTRAINT "table_layout_widths_object" CHECK (jsonb_typeof("widths") = 'object')
);
