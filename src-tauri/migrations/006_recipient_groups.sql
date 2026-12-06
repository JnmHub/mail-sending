-- schema v6 · 收件人分组 + 群发按分组选人
-- 同一个收件人可以在多个分组里；删除分组只删关系，不删收件人。

CREATE TABLE IF NOT EXISTS recipient_groups (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  name       TEXT    NOT NULL UNIQUE,
  created_at REAL    NOT NULL
);

CREATE TABLE IF NOT EXISTS recipient_group_members (
  group_id     INTEGER NOT NULL REFERENCES recipient_groups(id) ON DELETE CASCADE,
  recipient_id INTEGER NOT NULL REFERENCES recipients(id) ON DELETE CASCADE,
  PRIMARY KEY (group_id, recipient_id)
);

CREATE INDEX IF NOT EXISTS idx_group_members_recipient
  ON recipient_group_members(recipient_id);

-- 已有收件人全部放进「默认分组」，避免升级后看不到
INSERT INTO recipient_groups (name, created_at)
SELECT '默认分组', CAST(strftime('%s', 'now') AS REAL)
WHERE NOT EXISTS (SELECT 1 FROM recipient_groups);

INSERT OR IGNORE INTO recipient_group_members (group_id, recipient_id)
SELECT (SELECT id FROM recipient_groups ORDER BY id LIMIT 1), id FROM recipients;

ALTER TABLE campaigns ADD COLUMN group_id INTEGER NOT NULL DEFAULT 0;
