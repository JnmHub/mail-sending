-- schema v10 · 正文内嵌图片
-- 复用 campaign_attachments：inline=1 表示以 CID 内嵌到 HTML 正文。

ALTER TABLE campaign_attachments ADD COLUMN inline INTEGER NOT NULL DEFAULT 0;
ALTER TABLE campaign_attachments ADD COLUMN cid    TEXT    NOT NULL DEFAULT '';
