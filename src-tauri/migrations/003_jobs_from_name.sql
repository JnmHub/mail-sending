-- schema v3 · 队列快照补充发件人显示名（模板的 display_name）
-- jobs 里已经有 subject/body 快照，显示名也必须快照，否则改模板会影响已排队邮件。

ALTER TABLE jobs ADD COLUMN from_name TEXT NOT NULL DEFAULT '';
