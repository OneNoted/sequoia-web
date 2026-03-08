ALTER TABLE recruit_alert_events
    ADD COLUMN IF NOT EXISTS thread_id BIGINT;
