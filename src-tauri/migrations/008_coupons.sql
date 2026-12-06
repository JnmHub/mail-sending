-- schema v8 · 优惠券规则 + 发信时生成兑换码
-- 规则在生成队列时匹配客户；兑换码在真正发信前通过 sub2api 管理接口创建。

CREATE TABLE IF NOT EXISTS coupon_rules (
  id                 INTEGER PRIMARY KEY AUTOINCREMENT,
  name               TEXT    NOT NULL,
  enabled            INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  priority           INTEGER NOT NULL DEFAULT 0,

  -- 匹配条件；0 表示不限制（min_score/max_score 例外，默认 0–100）
  min_score          INTEGER NOT NULL DEFAULT 0,
  max_score          INTEGER NOT NULL DEFAULT 100,
  min_balance        REAL    NOT NULL DEFAULT 0,
  max_balance        REAL    NOT NULL DEFAULT 0,
  min_recharged      REAL    NOT NULL DEFAULT 0,
  max_recharged      REAL    NOT NULL DEFAULT 0,
  active_days_min    INTEGER NOT NULL DEFAULT 0,
  active_days_max    INTEGER NOT NULL DEFAULT 0,
  created_days_min   INTEGER NOT NULL DEFAULT 0,
  created_days_max   INTEGER NOT NULL DEFAULT 0,
  require_active     INTEGER NOT NULL DEFAULT 1 CHECK (require_active IN (0, 1)),

  -- 发券动作
  coupon_type        TEXT    NOT NULL DEFAULT 'balance'
                             CHECK (coupon_type IN ('balance', 'concurrency', 'subscription', 'invitation')),
  value              REAL    NOT NULL DEFAULT 0,
  validity_days      INTEGER NOT NULL DEFAULT 0,
  group_id           INTEGER,
  expires_in_days    INTEGER NOT NULL DEFAULT 0,
  message            TEXT    NOT NULL DEFAULT '',

  created_at         REAL    NOT NULL,
  updated_at         REAL    NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_coupon_rules_pick
  ON coupon_rules(enabled, priority DESC, id);

ALTER TABLE campaigns ADD COLUMN coupon_enabled INTEGER NOT NULL DEFAULT 1
  CHECK (coupon_enabled IN (0, 1));

ALTER TABLE jobs ADD COLUMN coupon_rule_id     INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_type        TEXT    NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN coupon_value       REAL    NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_validity_days INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_group_id    INTEGER;
ALTER TABLE jobs ADD COLUMN coupon_expires_in_days INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_code        TEXT    NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN coupon_status      TEXT    NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN coupon_error       TEXT    NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN coupon_expires_at  REAL    NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_attempts    INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN external_user_id   INTEGER NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_jobs_coupon
  ON jobs(coupon_status, coupon_attempts);
