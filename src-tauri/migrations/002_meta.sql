-- schema v2 · 内部元数据（规范 §14 之外的小表）
-- 只用来记录跨日配额重置的日期，避免每次启动都清零。

CREATE TABLE IF NOT EXISTS app_meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
