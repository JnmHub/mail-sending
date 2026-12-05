-- schema v4 · IMAP Sent 核对结果
-- 0 = 未核对，1 = 已在 Sent 文件夹找到该 Message-ID

ALTER TABLE jobs ADD COLUMN imap_verified INTEGER NOT NULL DEFAULT 0;
