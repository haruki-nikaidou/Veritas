-- The tool `frames`: single frames of videos as pictures.
ALTER TABLE "ai_background_task"."task"
    DROP CONSTRAINT "task_tool",
    ADD CONSTRAINT "task_tool" CHECK ("tool" IN ('ffmpeg', 'ffprobe', 'mkvmerge', 'mkvextract', 'bdinfo', 'frames'));
