DO $$
DECLARE old_constraint text;
BEGIN
    SELECT con.conname INTO old_constraint
    FROM pg_constraint con
    JOIN pg_class rel ON rel.oid = con.conrelid
    JOIN pg_namespace ns ON ns.oid = rel.relnamespace
    WHERE ns.nspname = 'public'
      AND rel.relname = 'recruit_alert_events'
      AND con.contype = 'u'
      AND con.conkey = ARRAY[
          (SELECT attnum FROM pg_attribute WHERE attrelid = rel.oid AND attname = 'source_guild_id'),
          (SELECT attnum FROM pg_attribute WHERE attrelid = rel.oid AND attname = 'discord_user_id'),
          (SELECT attnum FROM pg_attribute WHERE attrelid = rel.oid AND attname = 'cycle_started_at'),
          (SELECT attnum FROM pg_attribute WHERE attrelid = rel.oid AND attname = 'threshold_days')
      ];

    IF old_constraint IS NOT NULL THEN
        EXECUTE format('ALTER TABLE public.recruit_alert_events DROP CONSTRAINT %I', old_constraint);
    END IF;
END $$;

CREATE UNIQUE INDEX IF NOT EXISTS idx_recruit_alert_events_cycle_threshold_channel
    ON recruit_alert_events(source_guild_id, discord_user_id, cycle_started_at, threshold_days, channel_id);
