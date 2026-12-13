PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS schema_migrations (
    version    INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sources (
    id               TEXT PRIMARY KEY,
    name             TEXT NOT NULL,
    source_type      TEXT NOT NULL CHECK (source_type IN ('ics', 'http_pull', 'local_push', 'outlook_local')),
    enabled          INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    config_json      TEXT NOT NULL,
    last_sync_at     INTEGER,
    last_sync_status TEXT CHECK (last_sync_status IN ('ok', 'error')),
    last_sync_error  TEXT,
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS todos (
    id                          TEXT PRIMARY KEY,
    title                       TEXT NOT NULL CHECK (length(trim(title)) > 0),
    notes                       TEXT NOT NULL DEFAULT '',
    link                        TEXT NOT NULL DEFAULT '',
    kind                        TEXT NOT NULL DEFAULT 'task' CHECK (kind IN ('task', 'meeting')),
    important                   INTEGER NOT NULL DEFAULT 0 CHECK (important IN (0, 1)),
    urgent                      INTEGER NOT NULL DEFAULT 0 CHECK (urgent IN (0, 1)),

    schedule_kind               TEXT NOT NULL DEFAULT 'none' CHECK (schedule_kind IN ('none', 'all_day', 'timed')),
    start_date                  TEXT,
    end_date                    TEXT,
    start_at                    INTEGER,
    end_at                      INTEGER,

    remind_before_minutes       INTEGER CHECK (
        remind_before_minutes IS NULL
        OR (schedule_kind = 'timed' AND remind_before_minutes IN (0, 5, 10, 15, 30, 60))
    ),
    reminded_for_start_at       INTEGER,

    completed_at                INTEGER,
    auto_completed_for_end_at   INTEGER,

    source_id                   TEXT REFERENCES sources(id) ON DELETE SET NULL,
    external_id                 TEXT,

    sort_order                  INTEGER NOT NULL DEFAULT 0,

    created_at                  INTEGER NOT NULL,
    updated_at                  INTEGER NOT NULL,

    CHECK (
        (schedule_kind = 'none'    AND start_date IS NULL     AND end_date IS NULL     AND start_at IS NULL     AND end_at IS NULL) OR
        (schedule_kind = 'all_day' AND start_date IS NOT NULL AND end_date IS NOT NULL AND end_date >= start_date AND start_at IS NULL AND end_at IS NULL) OR
        (schedule_kind = 'timed'   AND start_date IS NULL     AND end_date IS NULL     AND start_at IS NOT NULL AND (end_at IS NULL OR end_at > start_at))
    ),
    CHECK (
        kind != 'meeting' OR (schedule_kind = 'timed' AND start_at IS NOT NULL AND end_at IS NOT NULL)
    ),
    CHECK (
        (source_id IS NULL AND external_id IS NULL) OR (source_id IS NOT NULL AND external_id IS NOT NULL)
    )
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_todos_source_external
    ON todos (source_id, external_id)
    WHERE source_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_todos_schedule_timed
    ON todos (start_at, end_at)
    WHERE schedule_kind = 'timed';

CREATE INDEX IF NOT EXISTS idx_todos_schedule_all_day
    ON todos (start_date, end_date)
    WHERE schedule_kind = 'all_day';

CREATE INDEX IF NOT EXISTS idx_todos_pending_meetings
    ON todos (end_at)
    WHERE kind = 'meeting' AND completed_at IS NULL;

CREATE TABLE IF NOT EXISTS app_settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL
);
