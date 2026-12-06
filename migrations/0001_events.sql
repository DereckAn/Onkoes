-- Cache of the ICS feeds (CALENDAR_ICS_URLS), rebuilt on every sync.
-- One row per occurrence; times are Unix seconds.
CREATE TABLE events (
    calendar INTEGER NOT NULL, -- position in CALENDAR_ICS_URLS
    uid      TEXT    NOT NULL,
    title    TEXT    NOT NULL,
    start_at INTEGER NOT NULL,
    end_at   INTEGER NOT NULL,
    all_day  INTEGER NOT NULL
);

CREATE INDEX events_by_calendar ON events (calendar);
CREATE INDEX events_by_start ON events (start_at);
