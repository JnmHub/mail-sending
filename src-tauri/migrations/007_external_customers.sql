-- schema v7 · sub2api 外部客户缓存
-- 通过管理员 API Key 拉取用户列表后本地缓存，供筛选、评分和导入分组。

CREATE TABLE IF NOT EXISTS external_customers (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  source              TEXT    NOT NULL DEFAULT 'sub2api',
  external_id         INTEGER NOT NULL,
  email               TEXT    NOT NULL,
  username            TEXT    NOT NULL DEFAULT '',
  role                TEXT    NOT NULL DEFAULT '',
  status              TEXT    NOT NULL DEFAULT '',
  balance             REAL    NOT NULL DEFAULT 0,
  frozen_balance      REAL    NOT NULL DEFAULT 0,
  total_recharged     REAL    NOT NULL DEFAULT 0,
  current_concurrency INTEGER NOT NULL DEFAULT 0,
  last_active_at      REAL    NOT NULL DEFAULT 0,
  last_used_at        REAL    NOT NULL DEFAULT 0,
  created_at          REAL    NOT NULL DEFAULT 0,
  updated_at          REAL    NOT NULL DEFAULT 0,
  notes               TEXT    NOT NULL DEFAULT '',
  synced_at           REAL    NOT NULL,
  UNIQUE(source, external_id)
);

CREATE INDEX IF NOT EXISTS idx_external_email
  ON external_customers(email);
CREATE INDEX IF NOT EXISTS idx_external_active
  ON external_customers(last_active_at, last_used_at);
