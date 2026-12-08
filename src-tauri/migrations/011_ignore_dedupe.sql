-- schema v11 · 任务级忽略 30 天去重
-- 默认仍去重；开启后允许把 30 天内已发送/失败的收件人重新加入队列。

ALTER TABLE campaigns ADD COLUMN ignore_dedupe INTEGER NOT NULL DEFAULT 0
  CHECK (ignore_dedupe IN (0, 1));
