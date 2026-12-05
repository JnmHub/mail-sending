-- schema v1 · 对应规范 §14
-- 时间统一为 unix 秒（REAL）

CREATE TABLE IF NOT EXISTS senders (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  email             TEXT    NOT NULL UNIQUE,
  client_id         TEXT    NOT NULL,
  refresh_token     TEXT    NOT NULL,
  display_name      TEXT    NOT NULL DEFAULT '',
  state             TEXT    NOT NULL DEFAULT 'cold'
                            CHECK (state IN ('cold', 'warming', 'ready', 'throttled', 'dead', 'blocked')),
  day_quota         INTEGER NOT NULL DEFAULT 4,
  sent_today        INTEGER NOT NULL DEFAULT 0,
  total_sent        INTEGER NOT NULL DEFAULT 0,
  fail_count        INTEGER NOT NULL DEFAULT 0,
  last_sent_at      REAL    NOT NULL DEFAULT 0,
  last_throttled_at REAL    NOT NULL DEFAULT 0,
  last_error        TEXT    NOT NULL DEFAULT '',
  created_at        REAL    NOT NULL,
  warmup_started_at REAL    NOT NULL DEFAULT 0,
  enabled           INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1))
);

CREATE INDEX IF NOT EXISTS idx_senders_pick
  ON senders(state, enabled, sent_today, last_sent_at);

CREATE TABLE IF NOT EXISTS recipients (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  email        TEXT    NOT NULL UNIQUE,
  name         TEXT    NOT NULL DEFAULT '',
  tags         TEXT    NOT NULL DEFAULT '',
  state        TEXT    NOT NULL DEFAULT 'pending'
                       CHECK (state IN ('pending', 'sending', 'sent', 'failed', 'bounced', 'unsubscribed')),
  last_sent_at REAL    NOT NULL DEFAULT 0,
  send_count   INTEGER NOT NULL DEFAULT 0,
  last_error   TEXT    NOT NULL DEFAULT '',
  created_at   REAL    NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_recipients_state
  ON recipients(state, last_sent_at);

CREATE TABLE IF NOT EXISTS templates (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  name         TEXT    NOT NULL,
  display_name TEXT    NOT NULL DEFAULT '',
  format       TEXT    NOT NULL DEFAULT 'text' CHECK (format IN ('text', 'html')),
  subject      TEXT    NOT NULL,
  body         TEXT    NOT NULL,
  variables    TEXT    NOT NULL DEFAULT '',
  copied_from  INTEGER NOT NULL DEFAULT 0,
  created_at   REAL    NOT NULL,
  updated_at   REAL    NOT NULL
);

CREATE TABLE IF NOT EXISTS campaigns (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  name           TEXT    NOT NULL,
  template_id    INTEGER NOT NULL REFERENCES templates(id),
  sender_ids     TEXT    NOT NULL,
  per_sender_cap INTEGER NOT NULL DEFAULT 4,
  gap_seconds    REAL    NOT NULL DEFAULT 3.0,
  batch_size     INTEGER NOT NULL DEFAULT 5,
  batch_interval REAL    NOT NULL DEFAULT 45.0,
  status         TEXT    NOT NULL DEFAULT 'draft'
                         CHECK (status IN ('draft', 'running', 'paused', 'done', 'aborted')),
  total          INTEGER NOT NULL DEFAULT 0,
  sent           INTEGER NOT NULL DEFAULT 0,
  failed         INTEGER NOT NULL DEFAULT 0,
  created_at     REAL    NOT NULL,
  started_at     REAL    NOT NULL DEFAULT 0,
  finished_at    REAL    NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS jobs (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  campaign_id   INTEGER NOT NULL REFERENCES campaigns(id),
  recipient_id  INTEGER NOT NULL REFERENCES recipients(id),
  sender_id     INTEGER NOT NULL REFERENCES senders(id),
  to_email      TEXT    NOT NULL,
  subject       TEXT    NOT NULL,
  body          TEXT    NOT NULL,
  format        TEXT    NOT NULL CHECK (format IN ('text', 'html')),
  status        TEXT    NOT NULL DEFAULT 'queued'
                        CHECK (status IN ('queued', 'sending', 'sent', 'failed', 'throttled', 'aborted')),
  attempts      INTEGER NOT NULL DEFAULT 0,
  message_id    TEXT    NOT NULL DEFAULT '',
  error         TEXT    NOT NULL DEFAULT '',
  scheduled_at  REAL    NOT NULL,
  sent_at       REAL    NOT NULL DEFAULT 0,

  -- 硬约束：一个 job 只能有一个收件人（规范 §14.5）
  CHECK (to_email NOT LIKE '%,%'),
  CHECK (to_email NOT LIKE '%;%')
);

CREATE INDEX IF NOT EXISTS idx_jobs_pick
  ON jobs(campaign_id, status, scheduled_at);

CREATE TABLE IF NOT EXISTS events (
  id        INTEGER PRIMARY KEY AUTOINCREMENT,
  job_id    INTEGER,
  sender_id INTEGER,
  at        REAL    NOT NULL,
  level     TEXT    NOT NULL,
  action    TEXT    NOT NULL,
  detail    TEXT    NOT NULL DEFAULT ''
);
