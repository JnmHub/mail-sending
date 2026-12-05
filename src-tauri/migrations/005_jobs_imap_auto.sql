-- schema v5 · 自动 IMAP 核对状态
-- imap_checked_at: 最近一次核对时间；imap_attempts: 未找到时的重试次数

ALTER TABLE jobs ADD COLUMN imap_checked_at REAL NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN imap_attempts INTEGER NOT NULL DEFAULT 0;
