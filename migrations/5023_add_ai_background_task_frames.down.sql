-- A task of a tool there is no longer has no place in the table: it goes, and nobody is told.
DELETE FROM "ai_background_task"."task" WHERE "tool" = 'frames';

ALTER TABLE "ai_background_task"."task"
    DROP CONSTRAINT "task_tool",
    ADD CONSTRAINT "task_tool" CHECK ("tool" IN ('ffmpeg', 'ffprobe', 'mkvmerge', 'mkvextract', 'bdinfo'));
