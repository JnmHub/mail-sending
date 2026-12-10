-- schema v12 · sub2api 运维：余额采样、日成本/利润、手动成本、倍率
-- 余额消耗按上游钱包聚合；同一 URL+Key 的多个 sub2api 账号只计一次。

CREATE TABLE IF NOT EXISTS ops_wallets (
  wallet_key   TEXT PRIMARY KEY,
  site_url     TEXT NOT NULL DEFAULT '',
  label        TEXT NOT NULL DEFAULT '',
  created_at   REAL NOT NULL,
  last_seen_at REAL NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS ops_accounts (
  account_id      INTEGER PRIMARY KEY,
  name            TEXT NOT NULL DEFAULT '',
  platform        TEXT NOT NULL DEFAULT '',
  site_url        TEXT NOT NULL DEFAULT '',
  status          TEXT NOT NULL DEFAULT '',
  wallet_key      TEXT NOT NULL DEFAULT '',
  multiplier      REAL NOT NULL DEFAULT 0,
  balance         REAL,
  currency        TEXT NOT NULL DEFAULT '',
  balance_status  TEXT NOT NULL DEFAULT '',
  last_probe_at   REAL NOT NULL DEFAULT 0,
  updated_at      REAL NOT NULL
);

CREATE TABLE IF NOT EXISTS ops_wallet_snapshots (
  id                 INTEGER PRIMARY KEY AUTOINCREMENT,
  wallet_key         TEXT NOT NULL,
  observed_at        REAL NOT NULL,
  balance            REAL NOT NULL,
  currency           TEXT NOT NULL DEFAULT '',
  source_account_id  INTEGER NOT NULL DEFAULT 0,
  source_received_at TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_ops_wallet_snapshots_pick
  ON ops_wallet_snapshots(wallet_key, observed_at);

CREATE TABLE IF NOT EXISTS ops_balance_events (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  wallet_key  TEXT NOT NULL,
  observed_at REAL NOT NULL,
  date        TEXT NOT NULL,
  kind        TEXT NOT NULL CHECK (kind IN ('consume', 'topup')),
  amount      REAL NOT NULL,
  balance     REAL NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ops_balance_events_date
  ON ops_balance_events(date, wallet_key);

CREATE TABLE IF NOT EXISTS ops_daily_wallets (
  wallet_key   TEXT NOT NULL,
  date         TEXT NOT NULL,
  cost         REAL NOT NULL DEFAULT 0,
  topup        REAL NOT NULL DEFAULT 0,
  known        INTEGER NOT NULL DEFAULT 0,
  sample_count INTEGER NOT NULL DEFAULT 0,
  updated_at   REAL NOT NULL,
  PRIMARY KEY (wallet_key, date)
);

CREATE TABLE IF NOT EXISTS ops_daily_accounts (
  account_id  INTEGER NOT NULL,
  date        TEXT NOT NULL,
  platform    TEXT NOT NULL DEFAULT '',
  user_charge REAL NOT NULL DEFAULT 0,
  updated_at  REAL NOT NULL,
  PRIMARY KEY (account_id, date)
);

CREATE TABLE IF NOT EXISTS ops_manual_costs (
  account_id INTEGER NOT NULL,
  date       TEXT NOT NULL,
  cost       REAL NOT NULL,
  note       TEXT NOT NULL DEFAULT '',
  updated_at REAL NOT NULL,
  PRIMARY KEY (account_id, date)
);

CREATE TABLE IF NOT EXISTS ops_multiplier_events (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id  INTEGER NOT NULL,
  observed_at REAL NOT NULL,
  old_value   REAL,
  new_value   REAL NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ops_multiplier_events_account
  ON ops_multiplier_events(account_id, observed_at);
