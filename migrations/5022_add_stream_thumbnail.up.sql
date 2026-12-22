-- Whether the platform bucket holds a frame of the packaged video,
-- `media/<id>/thumbnail.jpg`. False for videos packaged before, and for one
-- without a frame worth showing.
ALTER TABLE "stream"."submission"
    ADD COLUMN "thumbnail" boolean NOT NULL DEFAULT FALSE,
    ADD CONSTRAINT "submission_thumbnail" CHECK (NOT "thumbnail" OR "state" = 'ready');
