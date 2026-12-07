-- schema v9 · 群发任务附件
-- 附件文件保存在数据目录 attachments/<uuid>/ 下；表里记录路径、文件名、MIME 和大小。

CREATE TABLE IF NOT EXISTS campaign_attachments (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  campaign_id INTEGER NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
  path        TEXT    NOT NULL,
  filename    TEXT    NOT NULL,
  mime        TEXT    NOT NULL DEFAULT 'application/octet-stream',
  size        INTEGER NOT NULL DEFAULT 0,
  created_at  REAL    NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_campaign_attachments_campaign
  ON campaign_attachments(campaign_id);
