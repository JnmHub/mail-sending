use crate::coupons::CouponRule;
use crate::credentials::Credential;
use crate::sub2api::{CustomerFilter, ExternalCustomer};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

#[derive(Debug, Clone, Serialize)]
pub struct SenderDto {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub state: String,
    pub day_quota: i64,
    pub sent_today: i64,
    pub total_sent: i64,
    pub has_token: bool,
    pub last_error: String,
    pub last_sent_at: f64,
    pub last_throttled_at: f64,
    /// 冷却剩余秒数（0 表示未冷却）
    pub cooldown_remaining: i64,
    pub enabled: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct ImportStats {
    pub total: usize,
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

#[derive(Debug, Default, Serialize)]
pub struct ImportRecipientStats {
    pub total: usize,
    pub added: usize,
    pub skipped: usize,
    /// 新增到当前分组的关系数
    pub group_added: usize,
    /// 已在该分组
    pub group_skipped: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupDto {
    pub id: i64,
    pub name: String,
    pub count: i64,
    pub created_at: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecipientDto {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub tags: String,
    pub state: String,
    pub last_sent_at: f64,
    pub send_count: i64,
    pub last_error: String,
    pub created_at: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateDto {
    pub id: i64,
    pub name: String,
    pub display_name: String,
    pub format: String,
    pub subject: String,
    pub body: String,
    pub variables: String,
    pub copied_from: i64,
    pub created_at: f64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CampaignDto {
    pub id: i64,
    pub name: String,
    pub template_id: i64,
    pub sender_ids: Vec<i64>,
    pub per_sender_cap: i64,
    pub gap_seconds: f64,
    pub batch_size: i64,
    pub batch_interval: f64,
    pub status: String,
    pub total: i64,
    pub sent: i64,
    pub failed: i64,
    pub created_at: f64,
    pub started_at: f64,
    pub finished_at: f64,
    pub group_id: i64,
    pub coupon_enabled: bool,
    pub ignore_dedupe: bool,
    pub attachments: Vec<CampaignAttachment>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CampaignAttachment {
    pub id: i64,
    pub filename: String,
    pub mime: String,
    pub size: i64,
    pub inline: bool,
    pub cid: String,
    #[serde(skip)]
    pub path: String,
}

#[derive(Debug, Clone)]
pub struct NewCampaignAttachment {
    pub path: String,
    pub filename: String,
    pub mime: String,
    pub size: i64,
    pub inline: bool,
    pub cid: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsAccount {
    pub account_id: i64,
    pub name: String,
    pub platform: String,
    pub site_url: String,
    pub status: String,
    pub wallet_key: String,
    pub multiplier: f64,
    pub balance: Option<f64>,
    pub currency: String,
    pub balance_status: String,
    pub last_probe_at: f64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsWallet {
    pub wallet_key: String,
    pub site_url: String,
    pub label: String,
    pub created_at: f64,
    pub last_seen_at: f64,
}

#[derive(Debug, Clone)]
pub struct OpsWalletSnapshot {
    pub wallet_key: String,
    pub observed_at: f64,
    pub balance: f64,
    pub currency: String,
    pub source_account_id: i64,
    pub source_received_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsDailyWallet {
    pub wallet_key: String,
    pub date: String,
    pub cost: f64,
    pub topup: f64,
    /// 0 = unknown (no baseline), 1 = partial (sampled since first observation), 2 = full day.
    pub level: i64,
    pub sample_count: i64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsDailyAccount {
    pub account_id: i64,
    pub date: String,
    pub platform: String,
    pub user_charge: f64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsManualCost {
    pub account_id: i64,
    pub date: String,
    pub cost: f64,
    pub note: String,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CampaignStats {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub total: i64,
    pub sent: i64,
    pub failed: i64,
    pub queued: i64,
    pub sending: i64,
    pub aborted: i64,
    pub remaining: i64,
    pub started_at: f64,
    pub finished_at: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobDto {
    pub id: i64,
    pub campaign_id: i64,
    pub sender_id: i64,
    pub sender_email: String,
    pub to_email: String,
    pub subject: String,
    #[serde(skip)]
    pub body: String,
    pub from_name: String,
    pub format: String,
    pub status: String,
    pub attempts: i64,
    pub message_id: String,
    pub error: String,
    pub scheduled_at: f64,
    pub sent_at: f64,
    pub recipient_id: i64,
    pub imap_verified: bool,
    pub coupon_rule_id: i64,
    pub coupon_type: String,
    pub coupon_value: f64,
    pub coupon_validity_days: i64,
    pub coupon_group_id: Option<i64>,
    pub coupon_expires_in_days: i64,
    pub coupon_code: String,
    pub coupon_status: String,
    pub coupon_error: String,
    pub coupon_expires_at: f64,
    pub coupon_attempts: i64,
    pub external_user_id: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobDetailDto {
    #[serde(flatten)]
    pub job: JobDto,
    pub body: String,
}

impl From<JobDto> for JobDetailDto {
    fn from(job: JobDto) -> Self {
        let body = job.body.clone();
        Self { job, body }
    }
}

#[derive(Debug, Clone)]
pub struct NewJob {
    pub campaign_id: i64,
    pub recipient_id: i64,
    pub sender_id: i64,
    pub from_name: String,
    pub to_email: String,
    pub subject: String,
    pub body: String,
    pub format: String,
    pub scheduled_at: f64,
    pub coupon_rule_id: i64,
    pub coupon_type: String,
    pub coupon_value: f64,
    pub coupon_validity_days: i64,
    pub coupon_group_id: Option<i64>,
    pub coupon_expires_in_days: i64,
    pub coupon_expires_at: f64,
    pub external_user_id: i64,
}

fn merge_tags(global: &str, local: &str) -> String {
    let mut tags: Vec<String> = Vec::new();
    for item in global.split(',').chain(local.split(',')) {
        let tag = item.trim();
        if !tag.is_empty() && !tags.iter().any(|existing| existing == tag) {
            tags.push(tag.to_string());
        }
    }
    tags.join(",")
}

fn template_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TemplateDto> {
    Ok(TemplateDto {
        id: row.get(0)?,
        name: row.get(1)?,
        display_name: row.get(2)?,
        format: row.get(3)?,
        subject: row.get(4)?,
        body: row.get(5)?,
        variables: row.get(6)?,
        copied_from: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

fn campaign_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CampaignDto> {
    let ids: String = row.get(3)?;
    Ok(CampaignDto {
        id: row.get(0)?,
        name: row.get(1)?,
        template_id: row.get(2)?,
        sender_ids: serde_json::from_str(&ids).unwrap_or_default(),
        per_sender_cap: row.get(4)?,
        gap_seconds: row.get(5)?,
        batch_size: row.get(6)?,
        batch_interval: row.get(7)?,
        status: row.get(8)?,
        total: row.get(9)?,
        sent: row.get(10)?,
        failed: row.get(11)?,
        created_at: row.get(12)?,
        started_at: row.get(13)?,
        finished_at: row.get(14)?,
        group_id: row.get(15)?,
        coupon_enabled: row.get::<_, i64>(16)? != 0,
        ignore_dedupe: row.get::<_, i64>(17)? != 0,
        attachments: Vec::new(),
    })
}

fn external_customer_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ExternalCustomer> {
    Ok(ExternalCustomer {
        id: row.get(0)?,
        source: row.get(1)?,
        external_id: row.get(2)?,
        email: row.get(3)?,
        username: row.get(4)?,
        role: row.get(5)?,
        status: row.get(6)?,
        balance: row.get(7)?,
        frozen_balance: row.get(8)?,
        total_recharged: row.get(9)?,
        current_concurrency: row.get(10)?,
        last_active_at: row.get(11)?,
        last_used_at: row.get(12)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
        notes: row.get(15)?,
        synced_at: row.get(16)?,
    })
}

fn coupon_rule_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CouponRule> {
    Ok(CouponRule {
        id: row.get(0)?,
        name: row.get(1)?,
        enabled: row.get::<_, i64>(2)? != 0,
        priority: row.get(3)?,
        min_score: row.get(4)?,
        max_score: row.get(5)?,
        min_balance: row.get(6)?,
        max_balance: row.get(7)?,
        min_recharged: row.get(8)?,
        max_recharged: row.get(9)?,
        active_days_min: row.get(10)?,
        active_days_max: row.get(11)?,
        created_days_min: row.get(12)?,
        created_days_max: row.get(13)?,
        require_active: row.get::<_, i64>(14)? != 0,
        coupon_type: row.get(15)?,
        value: row.get(16)?,
        validity_days: row.get(17)?,
        group_id: row.get(18)?,
        expires_in_days: row.get(19)?,
        message: row.get(20)?,
        created_at: row.get(21)?,
        updated_at: row.get(22)?,
    })
}

fn job_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<JobDto> {
    Ok(JobDto {
        id: row.get(0)?,
        campaign_id: row.get(1)?,
        sender_id: row.get(2)?,
        sender_email: row.get(3)?,
        to_email: row.get(4)?,
        subject: row.get(5)?,
        body: row.get(6)?,
        from_name: row.get(7)?,
        format: row.get(8)?,
        status: row.get(9)?,
        attempts: row.get(10)?,
        message_id: row.get(11)?,
        error: row.get(12)?,
        scheduled_at: row.get(13)?,
        sent_at: row.get(14)?,
        recipient_id: row.get(15)?,
        imap_verified: row.get::<_, i64>(16)? != 0,
        coupon_rule_id: row.get(17)?,
        coupon_type: row.get(18)?,
        coupon_value: row.get(19)?,
        coupon_validity_days: row.get(20)?,
        coupon_group_id: row.get(21)?,
        coupon_expires_in_days: row.get(22)?,
        coupon_code: row.get(23)?,
        coupon_status: row.get(24)?,
        coupon_error: row.get(25)?,
        coupon_expires_at: row.get(26)?,
        coupon_attempts: row.get(27)?,
        external_user_id: row.get(28)?,
    })
}

pub struct Db {
    path: PathBuf,
}

impl Db {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn open(&self) -> rusqlite::Result<Connection> {
        let conn = Connection::open(&self.path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        Ok(conn)
    }

    pub fn init(&self) -> anyhow::Result<()> {
        let conn = Connection::open(&self.path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA journal_mode = WAL;")?;
        let mut version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            conn.execute_batch(include_str!("../migrations/001_init.sql"))?;
            conn.execute_batch("PRAGMA user_version = 1;")?;
            version = 1;
        }
        if version < 2 {
            conn.execute_batch(include_str!("../migrations/002_meta.sql"))?;
            conn.execute_batch("PRAGMA user_version = 2;")?;
            version = 2;
        }
        if version < 3 {
            conn.execute_batch(include_str!("../migrations/003_jobs_from_name.sql"))?;
            conn.execute_batch("PRAGMA user_version = 3;")?;
            version = 3;
        }
        if version < 4 {
            conn.execute_batch(include_str!("../migrations/004_jobs_imap.sql"))?;
            conn.execute_batch("PRAGMA user_version = 4;")?;
            version = 4;
        }
        if version < 5 {
            conn.execute_batch(include_str!("../migrations/005_jobs_imap_auto.sql"))?;
            conn.execute_batch("PRAGMA user_version = 5;")?;
            version = 5;
        }
        if version < 6 {
            conn.execute_batch(include_str!("../migrations/006_recipient_groups.sql"))?;
            conn.execute_batch("PRAGMA user_version = 6;")?;
            version = 6;
        }
        if version < 7 {
            conn.execute_batch(include_str!("../migrations/007_external_customers.sql"))?;
            conn.execute_batch("PRAGMA user_version = 7;")?;
            version = 7;
        }
        if version < 8 {
            conn.execute_batch(include_str!("../migrations/008_coupons.sql"))?;
            conn.execute_batch("PRAGMA user_version = 8;")?;
        }
        if version < 9 {
            conn.execute_batch(include_str!("../migrations/009_campaign_attachments.sql"))?;
            conn.execute_batch("PRAGMA user_version = 9;")?;
            version = 9;
        }
        if version < 10 {
            conn.execute_batch(include_str!("../migrations/010_inline_images.sql"))?;
            conn.execute_batch("PRAGMA user_version = 10;")?;
            version = 10;
        }
        if version < 11 {
            conn.execute_batch(include_str!("../migrations/011_ignore_dedupe.sql"))?;
            conn.execute_batch("PRAGMA user_version = 11;")?;
            version = 11;
        }
        if version < 12 {
            conn.execute_batch(include_str!("../migrations/012_ops_profit.sql"))?;
            conn.execute_batch("PRAGMA user_version = 12;")?;
            version = 12;
        }
        if version < 13 {
            conn.execute_batch(include_str!("../migrations/013_ops_wallet_locks.sql"))?;
            conn.execute_batch("PRAGMA user_version = 13;")?;
        }
        drop(conn);
        // 上次进程中断时 status=sending 的 job 结果未知，按 §17.4 退回队列（Q5）。
        self.recover_sending_jobs()?;
        self.maintenance()?;
        Ok(())
    }

    /// 启动/刷新时做一次轻量维护：
    /// - 跨日把 `sent_today` 归零（R11）
    /// - `warming` 满 7 天升 `ready`，日配额 8
    /// - `throttled` 满 24h 回到 `ready`
    pub fn maintenance(&self) -> anyhow::Result<()> {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        self.reset_daily(&today)?;

        let conn = self.open()?;
        let now = now();
        conn.execute(
            "UPDATE senders
             SET state = 'ready', day_quota = 8
             WHERE state = 'warming'
               AND warmup_started_at > 0
               AND warmup_started_at <= ?1",
            [now - 7.0 * 86_400.0],
        )?;
        conn.execute(
            "UPDATE senders
             SET state = 'ready'
             WHERE state = 'throttled'
               AND last_throttled_at > 0
               AND last_throttled_at <= ?1",
            [now - 86_400.0],
        )?;
        Ok(())
    }

    /// 用显式日期做配额重置，方便测试；返回是否真的重置了。
    pub fn reset_daily(&self, date: &str) -> anyhow::Result<bool> {
        let mut conn = self.open()?;
        let last: Option<String> = conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = 'quota_date'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if last.as_deref() == Some(date) {
            return Ok(false);
        }

        let tx = conn.transaction()?;
        tx.execute("UPDATE senders SET sent_today = 0", [])?;
        tx.execute(
            "INSERT INTO app_meta(key, value) VALUES('quota_date', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [date],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn list_senders(&self) -> anyhow::Result<Vec<SenderDto>> {
        self.maintenance()?;
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT id, email, display_name, state, day_quota, sent_today, total_sent,
                    (refresh_token <> '') AS has_token, last_error, last_sent_at, last_throttled_at, enabled
             FROM senders ORDER BY id",
        )?;
        let now = now();
        let rows = stmt.query_map([], |row| {
            let last_throttled_at: f64 = row.get(10)?;
            let cooldown = if last_throttled_at > 0.0 {
                (86_400.0 - (now - last_throttled_at)).max(0.0) as i64
            } else {
                0
            };
            Ok(SenderDto {
                id: row.get(0)?,
                email: row.get(1)?,
                display_name: row.get(2)?,
                state: row.get(3)?,
                day_quota: row.get(4)?,
                sent_today: row.get(5)?,
                total_sent: row.get(6)?,
                has_token: row.get::<_, i64>(7)? != 0,
                last_error: row.get(8)?,
                last_sent_at: row.get(9)?,
                last_throttled_at,
                cooldown_remaining: cooldown,
                enabled: row.get::<_, i64>(11)? != 0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn sender(&self, id: i64) -> anyhow::Result<Option<SenderDto>> {
        let conn = self.open()?;
        let now = now();
        let row = conn
            .query_row(
                "SELECT id, email, display_name, state, day_quota, sent_today, total_sent,
                        (refresh_token <> '') AS has_token, last_error, last_sent_at, last_throttled_at, enabled
                 FROM senders WHERE id = ?1",
                [id],
                |row| {
                    let last_throttled_at: f64 = row.get(10)?;
                    let cooldown = if last_throttled_at > 0.0 {
                        (86_400.0 - (now - last_throttled_at)).max(0.0) as i64
                    } else {
                        0
                    };
                    Ok(SenderDto {
                        id: row.get(0)?,
                        email: row.get(1)?,
                        display_name: row.get(2)?,
                        state: row.get(3)?,
                        day_quota: row.get(4)?,
                        sent_today: row.get(5)?,
                        total_sent: row.get(6)?,
                        has_token: row.get::<_, i64>(7)? != 0,
                        last_error: row.get(8)?,
                        last_sent_at: row.get(9)?,
                        last_throttled_at,
                        cooldown_remaining: cooldown,
                        enabled: row.get::<_, i64>(11)? != 0,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn import_credentials(
        &self,
        credentials: &[Credential],
        replace: bool,
    ) -> anyhow::Result<ImportStats> {
        let mut conn = self.open()?;
        let tx = conn.transaction()?;
        let mut stats = ImportStats {
            total: credentials.len(),
            ..Default::default()
        };
        let insert_new = "INSERT OR IGNORE INTO senders
            (email, client_id, refresh_token, display_name, state, day_quota, created_at, warmup_started_at)
            VALUES (?1, ?2, ?3, '', 'cold', 4, ?4, 0)";
        let replace_existing = "INSERT INTO senders
            (email, client_id, refresh_token, display_name, state, day_quota, created_at, warmup_started_at)
            VALUES (?1, ?2, ?3, '', 'cold', 4, ?4, 0)
            ON CONFLICT(email) DO UPDATE SET
                client_id = excluded.client_id,
                refresh_token = excluded.refresh_token";
        let ts = now();

        {
            let mut exists = tx.prepare("SELECT 1 FROM senders WHERE email = ?1")?;
            let mut stmt = tx.prepare(if replace {
                replace_existing
            } else {
                insert_new
            })?;
            for cred in credentials {
                let email = cred.email.trim().to_lowercase();
                let existed = exists
                    .query_row([&email], |row| row.get::<_, i64>(0))
                    .optional()?
                    .is_some();
                let changed = stmt.execute(params![
                    email,
                    cred.client_id,
                    cred.refresh_token,
                    ts
                ])?;
                if existed {
                    if replace {
                        stats.updated += 1;
                    } else {
                        stats.skipped += 1;
                    }
                } else if changed > 0 {
                    stats.added += 1;
                } else {
                    stats.skipped += 1;
                }
            }
        }

        tx.commit()?;
        Ok(stats)
    }

    pub fn sender_secret(&self, id: i64) -> anyhow::Result<Option<(String, String, String)>> {
        let conn = self.open()?;
        let row = conn
            .query_row(
                "SELECT email, client_id, refresh_token FROM senders WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        Ok(row)
    }

    pub fn record_verify_ok(&self, id: i64, new_refresh: Option<&str>) -> anyhow::Result<()> {
        let conn = self.open()?;
        // 换票成功说明授权仍有效：把 dead/blocked 拉回 ready。
        match new_refresh {
            Some(token) => conn.execute(
                "UPDATE senders
                 SET refresh_token = ?2,
                     last_error = '',
                     state = CASE WHEN state IN ('dead', 'blocked') THEN 'ready' ELSE state END
                 WHERE id = ?1",
                params![id, token],
            )?,
            None => conn.execute(
                "UPDATE senders
                 SET last_error = '',
                     state = CASE WHEN state IN ('dead', 'blocked') THEN 'ready' ELSE state END
                 WHERE id = ?1",
                [id],
            )?,
        };
        Ok(())
    }

    pub fn record_verify_err(
        &self,
        id: i64,
        new_state: Option<&str>,
        error: &str,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        match new_state {
            Some(state) => conn.execute(
                "UPDATE senders SET state = ?2, last_error = ?3 WHERE id = ?1",
                params![id, state, error],
            )?,
            None => conn.execute(
                "UPDATE senders SET last_error = ?2 WHERE id = ?1",
                params![id, error],
            )?,
        };
        Ok(())
    }

    pub fn patch_sender(
        &self,
        id: i64,
        display_name: Option<&str>,
        day_quota: Option<i64>,
        enabled: Option<bool>,
    ) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute(
            "UPDATE senders
             SET display_name = COALESCE(?2, display_name),
                 day_quota    = COALESCE(?3, day_quota),
                 enabled      = COALESCE(?4, enabled)
             WHERE id = ?1",
            params![id, display_name, day_quota, enabled],
        )?;
        Ok(changed > 0)
    }

    pub fn record_send_ok(&self, id: i64, at: f64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE senders
             SET sent_today = sent_today + 1,
                 total_sent = total_sent + 1,
                 last_sent_at = ?2,
                 fail_count = 0,
                 last_error = '',
                 warmup_started_at = CASE
                     WHEN state = 'cold' AND warmup_started_at = 0 THEN ?2
                     ELSE warmup_started_at
                 END,
                 state = CASE WHEN state = 'cold' THEN 'warming' ELSE state END
             WHERE id = ?1",
            params![id, at],
        )?;
        Ok(())
    }

    pub fn record_send_throttled(&self, id: i64, at: f64, detail: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE senders
             SET state = 'throttled',
                 last_throttled_at = ?2,
                 last_error = ?3,
                 fail_count = fail_count + 1
             WHERE id = ?1",
            params![id, at, detail],
        )?;
        Ok(())
    }

    pub fn record_send_dead(&self, id: i64, detail: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE senders
             SET state = 'dead', last_error = ?2, fail_count = fail_count + 1
             WHERE id = ?1",
            params![id, detail],
        )?;
        Ok(())
    }

    pub fn record_send_fail(&self, id: i64, detail: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE senders
             SET last_error = ?2, fail_count = fail_count + 1
             WHERE id = ?1",
            params![id, detail],
        )?;
        Ok(())
    }

    pub fn insert_event(
        &self,
        job_id: Option<i64>,
        sender_id: Option<i64>,
        level: &str,
        action: &str,
        detail: &str,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO events (job_id, sender_id, at, level, action, detail)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![job_id, sender_id, now(), level, action, detail],
        )?;
        Ok(())
    }

    pub fn import_recipients(
        &self,
        rows: &[crate::recipients::RecipientInput],
        tags: &str,
        group_id: i64,
    ) -> anyhow::Result<ImportRecipientStats> {
        let mut conn = self.open()?;
        let tx = conn.transaction()?;
        let mut stats = ImportRecipientStats {
            total: rows.len(),
            ..Default::default()
        };
        let ts = now();
        {
            let mut find = tx.prepare("SELECT id FROM recipients WHERE email = ?1")?;
            let mut insert = tx.prepare(
                "INSERT OR IGNORE INTO recipients (email, name, tags, state, created_at)
                 VALUES (?1, ?2, ?3, 'pending', ?4)",
            )?;
            let mut member = tx.prepare(
                "INSERT OR IGNORE INTO recipient_group_members (group_id, recipient_id)
                 VALUES (?1, ?2)",
            )?;
            for row in rows {
                let email = row.email.trim().to_lowercase();
                let merged = merge_tags(tags, &row.tags);
                let existing: Option<i64> = find
                    .query_row([&email], |row| row.get(0))
                    .optional()?;
                let recipient_id = match existing {
                    Some(id) => {
                        stats.skipped += 1;
                        id
                    }
                    None => {
                        insert.execute(params![email, row.name, merged, ts])?;
                        stats.added += 1;
                        tx.last_insert_rowid()
                    }
                };
                if group_id > 0 {
                    let changed = member.execute(params![group_id, recipient_id])?;
                    if changed > 0 {
                        stats.group_added += 1;
                    } else {
                        stats.group_skipped += 1;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(stats)
    }

    pub fn list_recipients(
        &self,
        group_id: i64,
        state: &str,
        query: &str,
        limit: i64,
        offset: i64,
    ) -> anyhow::Result<(Vec<RecipientDto>, i64)> {
        let conn = self.open()?;
        let in_group = "(?1 = 0 OR EXISTS (SELECT 1 FROM recipient_group_members m \
                        WHERE m.recipient_id = r.id AND m.group_id = ?1))";
        let total: i64 = conn.query_row(
            &format!(
                "SELECT COUNT(*) FROM recipients r
                 WHERE {in_group}
                   AND (?2 = '' OR r.state = ?2)
                   AND (?3 = '' OR r.email LIKE '%' || ?3 || '%' OR r.name LIKE '%' || ?3 || '%')"
            ),
            params![group_id, state, query],
            |row| row.get(0),
        )?;
        let mut stmt = conn.prepare(&format!(
            "SELECT r.id, r.email, r.name, r.tags, r.state, r.last_sent_at,
                    r.send_count, r.last_error, r.created_at
             FROM recipients r
             WHERE {in_group}
               AND (?2 = '' OR r.state = ?2)
               AND (?3 = '' OR r.email LIKE '%' || ?3 || '%' OR r.name LIKE '%' || ?3 || '%')
             ORDER BY r.id DESC LIMIT ?4 OFFSET ?5"
        ))?;
        let rows = stmt.query_map(params![group_id, state, query, limit, offset], |row| {
            Ok(RecipientDto {
                id: row.get(0)?,
                email: row.get(1)?,
                name: row.get(2)?,
                tags: row.get(3)?,
                state: row.get(4)?,
                last_sent_at: row.get(5)?,
                send_count: row.get(6)?,
                last_error: row.get(7)?,
                created_at: row.get(8)?,
            })
        })?;
        Ok((rows.collect::<Result<Vec<_>, _>>()?, total))
    }

    pub fn recipient(&self, id: i64) -> anyhow::Result<Option<RecipientDto>> {
        let conn = self.open()?;
        let row = conn
            .query_row(
                "SELECT id, email, name, tags, state, last_sent_at, send_count, last_error, created_at
                 FROM recipients WHERE id = ?1",
                [id],
                |row| {
                    Ok(RecipientDto {
                        id: row.get(0)?,
                        email: row.get(1)?,
                        name: row.get(2)?,
                        tags: row.get(3)?,
                        state: row.get(4)?,
                        last_sent_at: row.get(5)?,
                        send_count: row.get(6)?,
                        last_error: row.get(7)?,
                        created_at: row.get(8)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn recipient_counts(&self, group_id: i64) -> anyhow::Result<Vec<(String, i64)>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT r.state, COUNT(*)
             FROM recipients r
             WHERE (?1 = 0 OR EXISTS (
                 SELECT 1 FROM recipient_group_members m
                 WHERE m.recipient_id = r.id AND m.group_id = ?1
             ))
             GROUP BY r.state ORDER BY r.state",
        )?;
        let rows = stmt.query_map([group_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_groups(&self) -> anyhow::Result<Vec<GroupDto>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT g.id, g.name, g.created_at,
                    (SELECT COUNT(*) FROM recipient_group_members m WHERE m.group_id = g.id)
             FROM recipient_groups g ORDER BY g.id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(GroupDto {
                id: row.get(0)?,
                name: row.get(1)?,
                count: row.get(3)?,
                created_at: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn group(&self, id: i64) -> anyhow::Result<Option<GroupDto>> {
        let conn = self.open()?;
        let row = conn
            .query_row(
                "SELECT g.id, g.name, g.created_at,
                        (SELECT COUNT(*) FROM recipient_group_members m WHERE m.group_id = g.id)
                 FROM recipient_groups g WHERE g.id = ?1",
                [id],
                |row| {
                    Ok(GroupDto {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        count: row.get(3)?,
                        created_at: row.get(2)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn create_group(&self, name: &str) -> anyhow::Result<i64> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO recipient_groups (name, created_at) VALUES (?1, ?2)",
            params![name, now()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn rename_group(&self, id: i64, name: &str) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute(
            "UPDATE recipient_groups SET name = ?2 WHERE id = ?1",
            params![id, name],
        )?;
        Ok(changed > 0)
    }

    pub fn delete_group(&self, id: i64) -> anyhow::Result<()> {
        let conn = self.open()?;
        let used: i64 = conn.query_row(
            "SELECT COUNT(*) FROM campaigns WHERE group_id = ?1",
            [id],
            |row| row.get(0),
        )?;
        if used > 0 {
            anyhow::bail!("该分组已被 {used} 个群发任务引用，不能删除");
        }
        conn.execute("DELETE FROM recipient_groups WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn duplicate_group(&self, id: i64) -> anyhow::Result<Option<GroupDto>> {
        let Some(src) = self.group(id)? else {
            return Ok(None);
        };
        let mut conn = self.open()?;
        let tx = conn.transaction()?;
        let base = src.name.split(" 副本").next().unwrap_or(&src.name).trim();
        let mut n = 1;
        let new_name = loop {
            let candidate = if n == 1 {
                format!("{base} 副本")
            } else {
                format!("{base} 副本 {n}")
            };
            let exists: i64 = tx.query_row(
                "SELECT COUNT(*) FROM recipient_groups WHERE name = ?1",
                [&candidate],
                |row| row.get(0),
            )?;
            if exists == 0 {
                break candidate;
            }
            n += 1;
        };
        tx.execute(
            "INSERT INTO recipient_groups (name, created_at) VALUES (?1, ?2)",
            params![new_name, now()],
        )?;
        let new_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO recipient_group_members (group_id, recipient_id)
             SELECT ?1, recipient_id FROM recipient_group_members WHERE group_id = ?2",
            params![new_id, id],
        )?;
        tx.commit()?;
        self.group(new_id)
    }

    pub fn set_senders_enabled(&self, ids: &[i64], enabled: bool) -> anyhow::Result<usize> {
        let conn = self.open()?;
        let mut stmt = conn.prepare("UPDATE senders SET enabled = ?2 WHERE id = ?1")?;
        let mut changed = 0;
        for id in ids {
            changed += stmt.execute(params![id, enabled])?;
        }
        Ok(changed)
    }

    pub fn set_senders_quota(&self, ids: &[i64], day_quota: i64) -> anyhow::Result<usize> {
        let conn = self.open()?;
        let mut stmt = conn.prepare("UPDATE senders SET day_quota = ?2 WHERE id = ?1")?;
        let mut changed = 0;
        for id in ids {
            changed += stmt.execute(params![id, day_quota])?;
        }
        Ok(changed)
    }

    pub fn set_recipients_unsubscribed(&self, ids: &[i64]) -> anyhow::Result<usize> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "UPDATE recipients SET state = 'unsubscribed' WHERE id = ?1",
        )?;
        let mut changed = 0;
        for id in ids {
            changed += stmt.execute([id])?;
        }
        Ok(changed)
    }

    pub fn add_group_members(&self, group_id: i64, ids: &[i64]) -> anyhow::Result<usize> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "INSERT OR IGNORE INTO recipient_group_members (group_id, recipient_id)
             VALUES (?1, ?2)",
        )?;
        let mut changed = 0;
        for id in ids {
            changed += stmt.execute(params![group_id, id])?;
        }
        Ok(changed)
    }

    pub fn remove_group_members(&self, group_id: i64, ids: &[i64]) -> anyhow::Result<usize> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "DELETE FROM recipient_group_members WHERE group_id = ?1 AND recipient_id = ?2",
        )?;
        let mut changed = 0;
        for id in ids {
            changed += stmt.execute(params![group_id, id])?;
        }
        Ok(changed)
    }

    pub fn delete_recipient(&self, id: i64) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute("DELETE FROM recipients WHERE id = ?1", [id])?;
        Ok(changed > 0)
    }

    pub fn unsubscribe_email(&self, email: &str) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute(
            "INSERT INTO recipients (email, state, created_at) VALUES (?1, 'unsubscribed', ?2)
             ON CONFLICT(email) DO UPDATE SET state = 'unsubscribed'",
            params![email, now()],
        )?;
        Ok(changed > 0)
    }

    pub fn list_templates(&self) -> anyhow::Result<Vec<TemplateDto>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, display_name, format, subject, body, variables, copied_from, created_at, updated_at
             FROM templates ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], template_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn template(&self, id: i64) -> anyhow::Result<Option<TemplateDto>> {
        let conn = self.open()?;
        let row = conn
            .query_row(
                "SELECT id, name, display_name, format, subject, body, variables, copied_from, created_at, updated_at
                 FROM templates WHERE id = ?1",
                [id],
                template_from_row,
            )
            .optional()?;
        Ok(row)
    }

    pub fn create_template(
        &self,
        name: &str,
        display_name: &str,
        format: &str,
        subject: &str,
        body: &str,
        variables: &str,
    ) -> anyhow::Result<i64> {
        let conn = self.open()?;
        let ts = now();
        conn.execute(
            "INSERT INTO templates (name, display_name, format, subject, body, variables, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![name, display_name, format, subject, body, variables, ts],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_template(
        &self,
        id: i64,
        name: &str,
        display_name: &str,
        format: &str,
        subject: &str,
        body: &str,
        variables: &str,
    ) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute(
            "UPDATE templates
             SET name = ?2, display_name = ?3, format = ?4, subject = ?5, body = ?6,
                 variables = ?7, updated_at = ?8
             WHERE id = ?1",
            params![id, name, display_name, format, subject, body, variables, now()],
        )?;
        Ok(changed > 0)
    }

    pub fn duplicate_template(&self, id: i64) -> anyhow::Result<Option<TemplateDto>> {
        let Some(src) = self.template(id)? else {
            return Ok(None);
        };
        let conn = self.open()?;
        let base = src.name.split(" 副本").next().unwrap_or(&src.name).trim();
        let mut n = 1;
        let new_name = loop {
            let candidate = if n == 1 {
                format!("{base} 副本")
            } else {
                format!("{base} 副本 {n}")
            };
            let exists: i64 = conn.query_row(
                "SELECT COUNT(*) FROM templates WHERE name = ?1",
                [&candidate],
                |row| row.get(0),
            )?;
            if exists == 0 {
                break candidate;
            }
            n += 1;
        };
        let ts = now();
        conn.execute(
            "INSERT INTO templates (name, display_name, format, subject, body, variables, copied_from, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                new_name,
                src.display_name,
                src.format,
                src.subject,
                src.body,
                src.variables,
                id,
                ts
            ],
        )?;
        self.template(conn.last_insert_rowid())
    }

    pub fn delete_template(&self, id: i64) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute("DELETE FROM templates WHERE id = ?1", [id])?;
        Ok(changed > 0)
    }

    pub fn create_campaign(
        &self,
        name: &str,
        template_id: i64,
        sender_ids: &[i64],
        per_sender_cap: i64,
        gap_seconds: f64,
        batch_size: i64,
        batch_interval: f64,
        group_id: i64,
        coupon_enabled: bool,
        ignore_dedupe: bool,
    ) -> anyhow::Result<i64> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO campaigns
             (name, template_id, sender_ids, per_sender_cap, gap_seconds, batch_size, batch_interval, status, created_at, group_id, coupon_enabled, ignore_dedupe)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'draft', ?8, ?9, ?10, ?11)",
            params![
                name,
                template_id,
                serde_json::to_string(sender_ids)?,
                per_sender_cap,
                gap_seconds,
                batch_size,
                batch_interval,
                now(),
                group_id,
                coupon_enabled as i64,
                ignore_dedupe as i64
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_campaigns(&self) -> anyhow::Result<Vec<CampaignDto>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, template_id, sender_ids, per_sender_cap, gap_seconds,
                    batch_size, batch_interval, status, total, sent, failed,
                    created_at, started_at, finished_at, group_id, coupon_enabled, ignore_dedupe
             FROM campaigns ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], campaign_from_row)?;
        let mut campaigns = rows.collect::<Result<Vec<_>, _>>()?;
        for campaign in &mut campaigns {
            campaign.attachments = self.campaign_attachments(campaign.id)?;
        }
        Ok(campaigns)
    }

    pub fn campaign(&self, id: i64) -> anyhow::Result<Option<CampaignDto>> {
        let conn = self.open()?;
        let row = conn
            .query_row(
                "SELECT id, name, template_id, sender_ids, per_sender_cap, gap_seconds,
                        batch_size, batch_interval, status, total, sent, failed,
                        created_at, started_at, finished_at, group_id, coupon_enabled, ignore_dedupe
                 FROM campaigns WHERE id = ?1",
                [id],
                campaign_from_row,
            )
            .optional()?;
        let Some(mut campaign) = row else {
            return Ok(None);
        };
        campaign.attachments = self.campaign_attachments(id)?;
        Ok(Some(campaign))
    }

    pub fn data_dir(&self) -> &Path {
        self.path.parent().unwrap_or_else(|| Path::new("."))
    }

    pub fn replace_campaign_attachments(
        &self,
        campaign_id: i64,
        attachments: &[NewCampaignAttachment],
    ) -> anyhow::Result<()> {
        let mut conn = self.open()?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM campaign_attachments WHERE campaign_id = ?1",
            [campaign_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO campaign_attachments
                 (campaign_id, path, filename, mime, size, inline, cid, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            let now = now();
            for item in attachments {
                stmt.execute(params![
                    campaign_id,
                    item.path,
                    item.filename,
                    item.mime,
                    item.size,
                    item.inline as i64,
                    item.cid,
                    now
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn campaign_attachments(&self, campaign_id: i64) -> anyhow::Result<Vec<CampaignAttachment>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT id, filename, mime, size, inline, cid, path
             FROM campaign_attachments WHERE campaign_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([campaign_id], |row| {
            Ok(CampaignAttachment {
                id: row.get(0)?,
                filename: row.get(1)?,
                mime: row.get(2)?,
                size: row.get(3)?,
                inline: row.get::<_, i64>(4)? != 0,
                cid: row.get(5)?,
                path: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn ops_accounts(&self) -> anyhow::Result<Vec<OpsAccount>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT account_id, name, platform, site_url, status, wallet_key, multiplier,
                    balance, currency, balance_status, last_probe_at, updated_at
             FROM ops_accounts ORDER BY account_id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(OpsAccount {
                account_id: row.get(0)?,
                name: row.get(1)?,
                platform: row.get(2)?,
                site_url: row.get(3)?,
                status: row.get(4)?,
                wallet_key: row.get(5)?,
                multiplier: row.get(6)?,
                balance: row.get(7)?,
                currency: row.get(8)?,
                balance_status: row.get(9)?,
                last_probe_at: row.get(10)?,
                updated_at: row.get(11)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ops_upsert_account(
        &self,
        account_id: i64,
        name: &str,
        platform: &str,
        site_url: &str,
        status: &str,
        wallet_key: &str,
        multiplier: f64,
        balance: Option<f64>,
        currency: &str,
        balance_status: &str,
        last_probe_at: f64,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO ops_accounts
             (account_id, name, platform, site_url, status, wallet_key, multiplier, balance,
              currency, balance_status, last_probe_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(account_id) DO UPDATE SET
               name = excluded.name,
               platform = excluded.platform,
               site_url = excluded.site_url,
               status = excluded.status,
               wallet_key = excluded.wallet_key,
               multiplier = excluded.multiplier,
               balance = excluded.balance,
               currency = excluded.currency,
               balance_status = excluded.balance_status,
               last_probe_at = excluded.last_probe_at,
               updated_at = excluded.updated_at",
            params![
                account_id,
                name,
                platform,
                site_url,
                status,
                wallet_key,
                multiplier,
                balance,
                currency,
                balance_status,
                last_probe_at,
                now()
            ],
        )?;
        Ok(())
    }

    pub fn ops_wallets(&self) -> anyhow::Result<Vec<OpsWallet>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT wallet_key, site_url, label, created_at, last_seen_at
             FROM ops_wallets ORDER BY created_at",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(OpsWallet {
                wallet_key: row.get(0)?,
                site_url: row.get(1)?,
                label: row.get(2)?,
                created_at: row.get(3)?,
                last_seen_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn ops_upsert_wallet(&self, wallet_key: &str, site_url: &str, label: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        let at = now();
        conn.execute(
            "INSERT INTO ops_wallets (wallet_key, site_url, label, created_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(wallet_key) DO UPDATE SET
               site_url = excluded.site_url,
               label = excluded.label,
               last_seen_at = excluded.last_seen_at",
            params![wallet_key, site_url, label, at],
        )?;
        Ok(())
    }

    pub fn ops_last_wallet_snapshot(&self, wallet_key: &str) -> anyhow::Result<Option<OpsWalletSnapshot>> {
        let conn = self.open()?;
        Ok(conn
            .query_row(
                "SELECT wallet_key, observed_at, balance, currency, source_account_id,
                        source_received_at
                 FROM ops_wallet_snapshots
                 WHERE wallet_key = ?1 ORDER BY observed_at DESC, id DESC LIMIT 1",
                [wallet_key],
                |row| {
                    Ok(OpsWalletSnapshot {
                        wallet_key: row.get(0)?,
                        observed_at: row.get(1)?,
                        balance: row.get(2)?,
                        currency: row.get(3)?,
                        source_account_id: row.get(4)?,
                        source_received_at: row.get(5)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn ops_insert_wallet_snapshot(&self, snapshot: &OpsWalletSnapshot) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO ops_wallet_snapshots
             (wallet_key, observed_at, balance, currency, source_account_id, source_received_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                snapshot.wallet_key,
                snapshot.observed_at,
                snapshot.balance,
                snapshot.currency,
                snapshot.source_account_id,
                snapshot.source_received_at
            ],
        )?;
        Ok(())
    }

    pub fn ops_add_daily_wallet(
        &self,
        wallet_key: &str,
        date: &str,
        cost: f64,
        topup: f64,
        level: i64,
        samples: i64,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO ops_daily_wallets
             (wallet_key, date, cost, topup, known, sample_count, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(wallet_key, date) DO UPDATE SET
               cost = cost + excluded.cost,
               topup = topup + excluded.topup,
               known = MAX(known, excluded.known),
               sample_count = sample_count + excluded.sample_count,
               updated_at = excluded.updated_at",
            params![wallet_key, date, cost, topup, level, samples, now()],
        )?;
        Ok(())
    }

    pub fn ops_daily_wallets(&self, from: &str, to: &str) -> anyhow::Result<Vec<OpsDailyWallet>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT wallet_key, date, cost, topup, known, sample_count, updated_at
             FROM ops_daily_wallets WHERE date >= ?1 AND date <= ?2
             ORDER BY date, wallet_key",
        )?;
        let rows = stmt.query_map([from, to], |row| {
            Ok(OpsDailyWallet {
                wallet_key: row.get(0)?,
                date: row.get(1)?,
                cost: row.get(2)?,
                topup: row.get(3)?,
                level: row.get(4)?,
                sample_count: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn ops_upsert_daily_account(
        &self,
        account_id: i64,
        date: &str,
        platform: &str,
        user_charge: f64,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO ops_daily_accounts (account_id, date, platform, user_charge, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(account_id, date) DO UPDATE SET
               platform = excluded.platform,
               user_charge = excluded.user_charge,
               updated_at = excluded.updated_at",
            params![account_id, date, platform, user_charge, now()],
        )?;
        Ok(())
    }

    pub fn ops_daily_accounts(&self, from: &str, to: &str) -> anyhow::Result<Vec<OpsDailyAccount>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT account_id, date, platform, user_charge, updated_at
             FROM ops_daily_accounts WHERE date >= ?1 AND date <= ?2
             ORDER BY date, account_id",
        )?;
        let rows = stmt.query_map([from, to], |row| {
            Ok(OpsDailyAccount {
                account_id: row.get(0)?,
                date: row.get(1)?,
                platform: row.get(2)?,
                user_charge: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn ops_manual_costs(&self, from: &str, to: &str) -> anyhow::Result<Vec<OpsManualCost>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT account_id, date, cost, note, updated_at
             FROM ops_manual_costs WHERE date >= ?1 AND date <= ?2
             ORDER BY date, account_id",
        )?;
        let rows = stmt.query_map([from, to], |row| {
            Ok(OpsManualCost {
                account_id: row.get(0)?,
                date: row.get(1)?,
                cost: row.get(2)?,
                note: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn ops_set_manual_cost(
        &self,
        account_id: i64,
        date: &str,
        cost: f64,
        note: &str,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO ops_manual_costs (account_id, date, cost, note, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(account_id, date) DO UPDATE SET
               cost = excluded.cost,
               note = excluded.note,
               updated_at = excluded.updated_at",
            params![account_id, date, cost, note, now()],
        )?;
        Ok(())
    }

    pub fn ops_delete_manual_cost(&self, account_id: i64, date: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "DELETE FROM ops_manual_costs WHERE account_id = ?1 AND date = ?2",
            params![account_id, date],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ops_insert_balance_event(
        &self,
        wallet_key: &str,
        observed_at: f64,
        date: &str,
        kind: &str,
        amount: f64,
        balance: f64,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO ops_balance_events (wallet_key, observed_at, date, kind, amount, balance)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![wallet_key, observed_at, date, kind, amount, balance],
        )?;
        Ok(())
    }

    pub fn ops_insert_multiplier_event(
        &self,
        account_id: i64,
        old_value: Option<f64>,
        new_value: f64,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO ops_multiplier_events (account_id, observed_at, old_value, new_value)
             VALUES (?1, ?2, ?3, ?4)",
            params![account_id, now(), old_value, new_value],
        )?;
        Ok(())
    }

    pub fn ops_wallet_locks(&self) -> anyhow::Result<Vec<String>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare("SELECT wallet_key FROM ops_wallet_locks")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn ops_lock_wallet(&self, wallet_key: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT OR IGNORE INTO ops_wallet_locks (wallet_key, created_at) VALUES (?1, ?2)",
            params![wallet_key, now()],
        )?;
        Ok(())
    }

    pub fn ops_unlock_wallet(&self, wallet_key: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "DELETE FROM ops_wallet_locks WHERE wallet_key = ?1",
            [wallet_key],
        )?;
        Ok(())
    }

    pub fn ops_reassign_account_wallet(
        &self,
        account_id: i64,
        wallet_key: &str,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE ops_accounts SET wallet_key = ?2, updated_at = ?3 WHERE account_id = ?1",
            params![account_id, wallet_key, now()],
        )?;
        Ok(())
    }

    /// Move every account and all history from `source` into `target`.
    pub fn ops_merge_wallets(&self, target: &str, source: &str) -> anyhow::Result<()> {
        if target == source {
            return Ok(());
        }
        let conn = self.open()?;
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE ops_accounts SET wallet_key = ?1 WHERE wallet_key = ?2",
            params![target, source],
        )?;
        tx.execute(
            "INSERT INTO ops_daily_wallets (wallet_key, date, cost, topup, known, sample_count, updated_at)
             SELECT ?1, date, cost, topup, known, sample_count, updated_at
             FROM ops_daily_wallets WHERE wallet_key = ?2
             ON CONFLICT(wallet_key, date) DO UPDATE SET
               cost = cost + excluded.cost,
               topup = topup + excluded.topup,
               known = MAX(known, excluded.known),
               sample_count = sample_count + excluded.sample_count,
               updated_at = MAX(updated_at, excluded.updated_at)",
            params![target, source],
        )?;
        tx.execute(
            "DELETE FROM ops_daily_wallets WHERE wallet_key = ?1",
            [source],
        )?;
        tx.execute(
            "UPDATE ops_wallet_snapshots SET wallet_key = ?1 WHERE wallet_key = ?2",
            params![target, source],
        )?;
        tx.execute(
            "UPDATE ops_balance_events SET wallet_key = ?1 WHERE wallet_key = ?2",
            params![target, source],
        )?;
        tx.execute("DELETE FROM ops_wallets WHERE wallet_key = ?1", [source])?;
        tx.commit()?;
        Ok(())
    }

    pub fn ops_delete_wallet_if_empty(&self, wallet_key: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "DELETE FROM ops_wallets
             WHERE wallet_key = ?1
               AND NOT EXISTS (SELECT 1 FROM ops_accounts WHERE wallet_key = ?1)",
            [wallet_key],
        )?;
        Ok(())
    }

    pub fn start_campaign(&self, id: i64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE campaigns
             SET status = 'running',
                 started_at = CASE WHEN started_at = 0 THEN ?2 ELSE started_at END,
                 finished_at = 0
             WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    pub fn set_campaign_status(&self, id: i64, status: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE campaigns
             SET status = ?2,
                 finished_at = CASE
                     WHEN ?2 IN ('done', 'aborted') THEN ?3
                     ELSE finished_at
                 END
             WHERE id = ?1",
            params![id, status, now()],
        )?;
        Ok(())
    }

    pub fn set_campaign_total(&self, id: i64, total: i64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE campaigns SET total = ?2 WHERE id = ?1",
            params![id, total],
        )?;
        Ok(())
    }

    pub fn finish_campaign_if_idle(&self, id: i64) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let active: i64 = conn.query_row(
            "SELECT COUNT(*) FROM jobs WHERE campaign_id = ?1 AND status IN ('queued', 'sending')",
            [id],
            |row| row.get(0),
        )?;
        if active > 0 {
            return Ok(false);
        }
        let changed = conn.execute(
            "UPDATE campaigns SET status = 'done', finished_at = ?2
             WHERE id = ?1 AND status = 'running'",
            params![id, now()],
        )?;
        Ok(changed > 0)
    }

    pub fn abort_queued_jobs(&self, campaign_id: i64) -> anyhow::Result<usize> {
        let conn = self.open()?;
        let changed = conn.execute(
            "UPDATE jobs SET status = 'aborted'
             WHERE campaign_id = ?1 AND status = 'queued'",
            [campaign_id],
        )?;
        Ok(changed)
    }

    pub fn insert_jobs(&self, jobs: &[NewJob]) -> anyhow::Result<usize> {
        let mut conn = self.open()?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO jobs
                 (campaign_id, recipient_id, sender_id, from_name, to_email, subject, body,
                  format, status, scheduled_at, coupon_rule_id, coupon_type, coupon_value,
                  coupon_validity_days, coupon_group_id, coupon_expires_in_days,
                  coupon_expires_at, external_user_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'queued', ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            )?;
            for job in jobs {
                stmt.execute(params![
                    job.campaign_id,
                    job.recipient_id,
                    job.sender_id,
                    job.from_name,
                    job.to_email,
                    job.subject,
                    job.body,
                    job.format,
                    job.scheduled_at,
                    job.coupon_rule_id,
                    job.coupon_type,
                    job.coupon_value,
                    job.coupon_validity_days,
                    job.coupon_group_id,
                    job.coupon_expires_in_days,
                    job.coupon_expires_at,
                    job.external_user_id
                ])?;
            }
        }
        tx.commit()?;
        Ok(jobs.len())
    }

    pub fn next_queued_job(&self, campaign_id: i64, at: f64) -> anyhow::Result<Option<JobDto>> {
        let conn = self.open()?;
        let row = conn
            .query_row(
                "SELECT j.id, j.campaign_id, j.sender_id, COALESCE(s.email, ''), j.to_email,
                        j.subject, j.body, j.from_name, j.format, j.status, j.attempts,
                        j.message_id, j.error, j.scheduled_at, j.sent_at, j.recipient_id, j.imap_verified,
                        j.coupon_rule_id, j.coupon_type, j.coupon_value, j.coupon_validity_days,
                        j.coupon_group_id, j.coupon_expires_in_days, j.coupon_code, j.coupon_status,
                        j.coupon_error,
                        j.coupon_expires_at, j.coupon_attempts, j.external_user_id
                 FROM jobs j LEFT JOIN senders s ON s.id = j.sender_id
                 WHERE j.campaign_id = ?1 AND j.status = 'queued' AND j.scheduled_at <= ?2
                 ORDER BY j.scheduled_at, j.id LIMIT 1",
                params![campaign_id, at],
                job_from_row,
            )
            .optional()?;
        Ok(row)
    }

    pub fn claim_next_job(&self, campaign_id: i64, at: f64) -> anyhow::Result<Option<JobDto>> {
        let mut conn = self.open()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let row = tx
            .query_row(
                "SELECT j.id, j.campaign_id, j.sender_id, COALESCE(s.email, ''), j.to_email,
                        j.subject, j.body, j.from_name, j.format, j.status, j.attempts,
                        j.message_id, j.error, j.scheduled_at, j.sent_at, j.recipient_id, j.imap_verified,
                        j.coupon_rule_id, j.coupon_type, j.coupon_value, j.coupon_validity_days,
                        j.coupon_group_id, j.coupon_expires_in_days, j.coupon_code, j.coupon_status,
                        j.coupon_error,
                        j.coupon_expires_at, j.coupon_attempts, j.external_user_id
                 FROM jobs j LEFT JOIN senders s ON s.id = j.sender_id
                 WHERE j.campaign_id = ?1 AND j.status = 'queued' AND j.scheduled_at <= ?2
                 ORDER BY j.scheduled_at, j.id LIMIT 1",
                params![campaign_id, at],
                job_from_row,
            )
            .optional()?;
        let Some(mut job) = row else {
            tx.rollback()?;
            return Ok(None);
        };
        let changed = tx.execute(
            "UPDATE jobs SET status = 'sending' WHERE id = ?1 AND status = 'queued'",
            [job.id],
        )?;
        if changed == 0 {
            tx.rollback()?;
            return Ok(None);
        }
        tx.commit()?;
        job.status = "sending".to_string();
        Ok(Some(job))
    }

    pub fn set_job_sending(&self, job_id: i64, sender_id: i64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs SET status = 'sending', sender_id = ?2 WHERE id = ?1",
            params![job_id, sender_id],
        )?;
        Ok(())
    }

    pub fn job_sent(&self, job_id: i64, message_id: &str, at: f64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs SET status = 'sent', message_id = ?2, sent_at = ?3, error = ''
             WHERE id = ?1",
            params![job_id, message_id, at],
        )?;
        Ok(())
    }

    pub fn job_requeue(&self, job_id: i64, error: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs SET status = 'queued', error = ?2 WHERE id = ?1",
            params![job_id, error],
        )?;
        Ok(())
    }

    pub fn job_retry(&self, job_id: i64, at: f64, error: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs
             SET status = 'queued', attempts = attempts + 1, scheduled_at = ?2, error = ?3
             WHERE id = ?1",
            params![job_id, at, error],
        )?;
        Ok(())
    }

    pub fn job_failed(&self, job_id: i64, error: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs SET status = 'failed', error = ?2 WHERE id = ?1",
            params![job_id, error],
        )?;
        Ok(())
    }

    pub fn job_detail(
        &self,
        campaign_id: i64,
        job_id: i64,
    ) -> anyhow::Result<Option<JobDetailDto>> {
        let conn = self.open()?;
        let row = conn
            .query_row(
                "SELECT j.id, j.campaign_id, j.sender_id, COALESCE(s.email, ''), j.to_email,
                        j.subject, j.body, j.from_name, j.format, j.status, j.attempts,
                        j.message_id, j.error, j.scheduled_at, j.sent_at, j.recipient_id,
                        j.imap_verified, j.coupon_rule_id, j.coupon_type, j.coupon_value,
                        j.coupon_validity_days, j.coupon_group_id, j.coupon_expires_in_days,
                        j.coupon_code, j.coupon_status, j.coupon_error,
                        j.coupon_expires_at, j.coupon_attempts, j.external_user_id
                 FROM jobs j LEFT JOIN senders s ON s.id = j.sender_id
                 WHERE j.campaign_id = ?1 AND j.id = ?2",
                params![campaign_id, job_id],
                job_from_row,
            )
            .optional()?;
        Ok(row.map(JobDetailDto::from))
    }

    pub fn update_job_content(
        &self,
        campaign_id: i64,
        job_id: i64,
        subject: &str,
        body: &str,
    ) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute(
            "UPDATE jobs SET subject = ?3, body = ?4
             WHERE campaign_id = ?1 AND id = ?2 AND status = 'queued'",
            params![campaign_id, job_id, subject, body],
        )?;
        Ok(changed > 0)
    }

    pub fn set_job_coupon_created(
        &self,
        job_id: i64,
        code: &str,
        expires_at: f64,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs
             SET coupon_code = ?2, coupon_status = 'created', coupon_error = '',
                 coupon_expires_at = ?3
             WHERE id = ?1",
            params![job_id, code, expires_at],
        )?;
        Ok(())
    }

    pub fn update_job_rendered(&self, job_id: i64, subject: &str, body: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs SET subject = ?2, body = ?3 WHERE id = ?1",
            params![job_id, subject, body],
        )?;
        Ok(())
    }

    pub fn set_job_coupon_failed(&self, job_id: i64, error: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs SET coupon_status = 'failed', coupon_error = ?2 WHERE id = ?1",
            params![job_id, error],
        )?;
        Ok(())
    }

    pub fn job_coupon_retry(
        &self,
        job_id: i64,
        at: f64,
        error: &str,
    ) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs
             SET status = 'queued', coupon_status = 'failed', coupon_error = ?2,
                 coupon_attempts = coupon_attempts + 1, scheduled_at = ?3, error = ?2
             WHERE id = ?1",
            params![job_id, error, at],
        )?;
        Ok(())
    }

    pub fn job_coupon_failed(&self, job_id: i64, error: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs
             SET status = 'failed', coupon_status = 'failed', coupon_error = ?2,
                 coupon_attempts = coupon_attempts + 1, error = ?2
             WHERE id = ?1",
            params![job_id, error],
        )?;
        Ok(())
    }

    pub fn sent_count_for_sender(&self, campaign_id: i64, sender_id: i64) -> anyhow::Result<i64> {
        let conn = self.open()?;
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM jobs
             WHERE campaign_id = ?1 AND sender_id = ?2 AND status IN ('sent', 'sending')",
            params![campaign_id, sender_id],
            |row| row.get(0),
        )?)
    }

    pub fn record_recipient_sent(&self, id: i64, at: f64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE recipients
             SET state = 'sent', last_sent_at = ?2, send_count = send_count + 1, last_error = ''
             WHERE id = ?1",
            params![id, at],
        )?;
        Ok(())
    }

    pub fn record_recipient_failed(&self, id: i64, error: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE recipients SET state = 'failed', last_error = ?2 WHERE id = ?1",
            params![id, error],
        )?;
        Ok(())
    }

    pub fn increment_campaign_sent(&self, id: i64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute("UPDATE campaigns SET sent = sent + 1 WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn increment_campaign_failed(&self, id: i64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE campaigns SET failed = failed + 1 WHERE id = ?1",
            [id],
        )?;
        Ok(())
    }

    pub fn campaign_stats(&self, id: i64) -> anyhow::Result<Option<CampaignStats>> {
        let Some(campaign) = self.campaign(id)? else {
            return Ok(None);
        };
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT status, COUNT(*) FROM jobs WHERE campaign_id = ?1 GROUP BY status",
        )?;
        let counts = stmt.query_map([id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut stats = CampaignStats {
            id: campaign.id,
            name: campaign.name,
            status: campaign.status,
            total: campaign.total,
            sent: campaign.sent,
            failed: campaign.failed,
            started_at: campaign.started_at,
            finished_at: campaign.finished_at,
            ..Default::default()
        };
        for item in counts {
            let (status, count) = item?;
            match status.as_str() {
                "queued" => stats.queued = count,
                "sending" => stats.sending = count,
                "aborted" => stats.aborted = count,
                "failed" => stats.failed = count,
                "sent" => stats.sent = count,
                _ => {}
            }
        }
        stats.remaining = stats.total - stats.sent - stats.failed - stats.aborted;
        Ok(Some(stats))
    }

    pub fn list_jobs(&self, campaign_id: i64, limit: i64) -> anyhow::Result<Vec<JobDto>> {
        self.list_jobs_filtered(campaign_id, None, limit, 0)
    }

    pub fn list_jobs_filtered(
        &self,
        campaign_id: i64,
        status: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> anyhow::Result<Vec<JobDto>> {
        let conn = self.open()?;
        let base_select = "SELECT j.id, j.campaign_id, j.sender_id, COALESCE(s.email, ''), j.to_email,
                    j.subject, j.body, j.from_name, j.format, j.status, j.attempts,
                    j.message_id, j.error, j.scheduled_at, j.sent_at, j.recipient_id, j.imap_verified,
                    j.coupon_rule_id, j.coupon_type, j.coupon_value, j.coupon_validity_days,
                    j.coupon_group_id, j.coupon_expires_in_days, j.coupon_code, j.coupon_status,
                    j.coupon_error,
                    j.coupon_expires_at, j.coupon_attempts, j.external_user_id
             FROM jobs j LEFT JOIN senders s ON s.id = j.sender_id";
        let order = match status {
            Some("queued") => "ORDER BY j.id ASC",
            Some("sent") | Some("failed") | Some("aborted") => "ORDER BY j.sent_at DESC, j.id DESC",
            _ => {
                "ORDER BY CASE j.status
                     WHEN 'sending' THEN 0
                     WHEN 'failed' THEN 1
                     WHEN 'sent' THEN 2
                     WHEN 'queued' THEN 3
                     ELSE 4
                 END ASC, j.sent_at DESC, j.id ASC"
            }
        };
        if let Some(status) = status {
            let sql = format!(
                "{base_select} WHERE j.campaign_id = ?1 AND j.status = ?2 {order} LIMIT ?3 OFFSET ?4"
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(params![campaign_id, status, limit, offset], job_from_row)?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        } else {
            let sql = format!("{base_select} WHERE j.campaign_id = ?1 {order} LIMIT ?2 OFFSET ?3");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(params![campaign_id, limit, offset], job_from_row)?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        }
    }

    pub fn unverified_sent_jobs(
        &self,
        campaign_id: i64,
        limit: i64,
    ) -> anyhow::Result<Vec<JobDto>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT j.id, j.campaign_id, j.sender_id, COALESCE(s.email, ''), j.to_email,
                    j.subject, j.body, j.from_name, j.format, j.status, j.attempts,
                    j.message_id, j.error, j.scheduled_at, j.sent_at, j.recipient_id, j.imap_verified,
                        j.coupon_rule_id, j.coupon_type, j.coupon_value, j.coupon_validity_days,
                        j.coupon_group_id, j.coupon_expires_in_days, j.coupon_code, j.coupon_status,
                        j.coupon_error,
                        j.coupon_expires_at, j.coupon_attempts, j.external_user_id
             FROM jobs j LEFT JOIN senders s ON s.id = j.sender_id
             WHERE j.campaign_id = ?1 AND j.status = 'sent' AND j.imap_verified = 0
             ORDER BY j.sent_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![campaign_id, limit], job_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn mark_job_verified(&self, job_id: i64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs
             SET imap_verified = 1, imap_checked_at = ?2, imap_attempts = imap_attempts + 1
             WHERE id = ?1",
            params![job_id, now()],
        )?;
        Ok(())
    }

    /// 自动核对没找到 / 读取失败时记一次尝试，稍后再试。
    pub fn mark_job_imap_attempt(&self, job_id: i64) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "UPDATE jobs
             SET imap_checked_at = ?2, imap_attempts = imap_attempts + 1
             WHERE id = ?1",
            params![job_id, now()],
        )?;
        Ok(())
    }

    /// 自动核对候选：已发送、未核对、至少 15 秒前发出、失败次数 < 3、距上次尝试 ≥ 5 分钟。
    pub fn jobs_to_verify(&self, now: f64, limit: i64) -> anyhow::Result<Vec<JobDto>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT j.id, j.campaign_id, j.sender_id, COALESCE(s.email, ''), j.to_email,
                    j.subject, j.body, j.from_name, j.format, j.status, j.attempts,
                    j.message_id, j.error, j.scheduled_at, j.sent_at, j.recipient_id, j.imap_verified,
                        j.coupon_rule_id, j.coupon_type, j.coupon_value, j.coupon_validity_days,
                        j.coupon_group_id, j.coupon_expires_in_days, j.coupon_code, j.coupon_status,
                        j.coupon_error,
                        j.coupon_expires_at, j.coupon_attempts, j.external_user_id
             FROM jobs j LEFT JOIN senders s ON s.id = j.sender_id
             WHERE j.status = 'sent'
               AND j.imap_verified = 0
               AND j.sent_at > 0
               AND j.sent_at <= ?1
               AND j.imap_attempts < 3
               AND (j.imap_checked_at = 0 OR j.imap_checked_at <= ?2)
             ORDER BY j.sent_at LIMIT ?3",
        )?;
        let rows = stmt.query_map(
            params![now - 15.0, now - 300.0, limit],
            job_from_row,
        )?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn mark_recipient_bounced(&self, email: &str) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute(
            "UPDATE recipients
             SET state = 'bounced', last_error = '服务器退信（IMAP 扫描）'
             WHERE email = ?1 AND state IN ('sent', 'failed')",
            [email],
        )?;
        Ok(changed > 0)
    }

    pub fn pick_running_campaign(&self) -> anyhow::Result<Option<CampaignDto>> {
        let conn = self.open()?;
        let row = conn
            .query_row(
                "SELECT id, name, template_id, sender_ids, per_sender_cap, gap_seconds,
                        batch_size, batch_interval, status, total, sent, failed,
                        created_at, started_at, finished_at, group_id, coupon_enabled, ignore_dedupe
                 FROM campaigns WHERE status = 'running'
                 ORDER BY started_at, id LIMIT 1",
                [],
                campaign_from_row,
            )
            .optional()?;
        Ok(row)
    }

    pub fn recover_sending_jobs(&self) -> anyhow::Result<usize> {
        let conn = self.open()?;
        let changed = conn.execute(
            "UPDATE jobs SET status = 'queued', attempts = attempts + 1
             WHERE status = 'sending'",
            [],
        )?;
        Ok(changed)
    }

    /// 建队列时挑出可发送的收件人：待发/失败、30 天内没发过、没有排队中的 job。
    pub fn eligible_recipients(
        &self,
        dedupe_days: i64,
        group_id: i64,
        include_sent: bool,
    ) -> anyhow::Result<Vec<RecipientDto>> {
        let conn = self.open()?;
        let cutoff = now() - dedupe_days as f64 * 86_400.0;
        let state_clause = if include_sent {
            "r.state IN ('pending', 'failed', 'sent')"
        } else {
            "r.state IN ('pending', 'failed')"
        };
        let dedupe_clause = if include_sent {
            "1 = 1"
        } else {
            "(r.last_sent_at = 0 OR r.last_sent_at < ?1)"
        };
        let sql = format!(
            "SELECT r.id, r.email, r.name, r.tags, r.state, r.last_sent_at,
                    r.send_count, r.last_error, r.created_at
             FROM recipients r
             WHERE {state_clause}
               AND {dedupe_clause}
               AND (?2 = 0 OR EXISTS (
                   SELECT 1 FROM recipient_group_members gm
                   WHERE gm.recipient_id = r.id AND gm.group_id = ?2
               ))
               AND NOT EXISTS (
                   SELECT 1 FROM jobs j
                   WHERE j.recipient_id = r.id AND j.status IN ('queued', 'sending')
               )
             ORDER BY r.id"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params![cutoff, group_id], |row| {
            Ok(RecipientDto {
                id: row.get(0)?,
                email: row.get(1)?,
                name: row.get(2)?,
                tags: row.get(3)?,
                state: row.get(4)?,
                last_sent_at: row.get(5)?,
                send_count: row.get(6)?,
                last_error: row.get(7)?,
                created_at: row.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn meta_get(&self, key: &str) -> anyhow::Result<Option<String>> {
        let conn = self.open()?;
        Ok(conn
            .query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn meta_set(&self, key: &str, value: &str) -> anyhow::Result<()> {
        let conn = self.open()?;
        conn.execute(
            "INSERT INTO app_meta(key, value) VALUES(?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    pub fn upsert_external_customers(
        &self,
        customers: &[ExternalCustomer],
        synced_at: f64,
    ) -> anyhow::Result<usize> {
        let mut conn = self.open()?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO external_customers
                 (source, external_id, email, username, role, status, balance, frozen_balance,
                  total_recharged, current_concurrency, last_active_at, last_used_at, created_at,
                  updated_at, notes, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
                 ON CONFLICT(source, external_id) DO UPDATE SET
                   email = excluded.email,
                   username = excluded.username,
                   role = excluded.role,
                   status = excluded.status,
                   balance = excluded.balance,
                   frozen_balance = excluded.frozen_balance,
                   total_recharged = excluded.total_recharged,
                   current_concurrency = excluded.current_concurrency,
                   last_active_at = excluded.last_active_at,
                   last_used_at = excluded.last_used_at,
                   created_at = excluded.created_at,
                   updated_at = excluded.updated_at,
                   notes = excluded.notes,
                   synced_at = excluded.synced_at",
            )?;
            for customer in customers {
                stmt.execute(params![
                    "sub2api",
                    customer.external_id,
                    customer.email,
                    customer.username,
                    customer.role,
                    customer.status,
                    customer.balance,
                    customer.frozen_balance,
                    customer.total_recharged,
                    customer.current_concurrency,
                    customer.last_active_at,
                    customer.last_used_at,
                    customer.created_at,
                    customer.updated_at,
                    customer.notes,
                    synced_at
                ])?;
            }
        }
        // 全量同步后，把本次没出现的用户清掉
        tx.execute(
            "DELETE FROM external_customers WHERE source = 'sub2api' AND synced_at < ?1",
            [synced_at],
        )?;
        tx.commit()?;
        Ok(customers.len())
    }

    pub fn count_external_customers(&self) -> anyhow::Result<i64> {
        let conn = self.open()?;
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM external_customers WHERE source = 'sub2api'",
            [],
            |row| row.get(0),
        )?)
    }

    pub fn list_external_customers(
        &self,
        filter: &CustomerFilter,
    ) -> anyhow::Result<Vec<ExternalCustomer>> {
        let conn = self.open()?;
        let query = filter.q.trim();
        let mut stmt = conn.prepare(
            "SELECT id, source, external_id, email, username, role, status, balance,
                    frozen_balance, total_recharged, current_concurrency, last_active_at,
                    last_used_at, created_at, updated_at, notes, synced_at
             FROM external_customers
             WHERE source = 'sub2api'
               AND (?1 = '' OR email LIKE '%' || ?1 || '%' OR username LIKE '%' || ?1 || '%')
               AND (?2 = '' OR status = ?2)
               AND (?3 = '' OR role = ?3)
               AND (?4 = 0 OR last_active_at = 0 OR last_active_at < ?4)
               AND (?5 = 0 OR last_used_at = 0 OR last_used_at < ?5)
               AND (?6 = 0 OR created_at >= ?6)
               AND (?7 = 0 OR created_at <= ?7)
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(
            params![
                query,
                filter.status.trim(),
                filter.role.trim(),
                filter.last_active_before,
                filter.last_used_before,
                filter.created_from,
                filter.created_to
            ],
            external_customer_from_row,
        )?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn external_customers_by_ids(&self, ids: &[i64]) -> anyhow::Result<Vec<ExternalCustomer>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.open()?;
        let placeholders = std::iter::repeat("?")
            .take(ids.len())
            .collect::<Vec<_>>()
            .join(",");
        let mut stmt = conn.prepare(&format!(
            "SELECT id, source, external_id, email, username, role, status, balance,
                    frozen_balance, total_recharged, current_concurrency, last_active_at,
                    last_used_at, created_at, updated_at, notes, synced_at
             FROM external_customers WHERE id IN ({placeholders})"
        ))?;
        let rows = stmt.query_map(rusqlite::params_from_iter(ids), external_customer_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn external_customer_by_email(
        &self,
        email: &str,
    ) -> anyhow::Result<Option<ExternalCustomer>> {
        let conn = self.open()?;
        Ok(conn
            .query_row(
                "SELECT id, source, external_id, email, username, role, status, balance,
                        frozen_balance, total_recharged, current_concurrency, last_active_at,
                        last_used_at, created_at, updated_at, notes, synced_at
                 FROM external_customers
                 WHERE source = 'sub2api' AND email = ?1
                 LIMIT 1",
                [email],
                external_customer_from_row,
            )
            .optional()?)
    }

    pub fn list_coupon_rules(&self) -> anyhow::Result<Vec<CouponRule>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, enabled, priority, min_score, max_score, min_balance,
                    max_balance, min_recharged, max_recharged, active_days_min,
                    active_days_max, created_days_min, created_days_max, require_active,
                    coupon_type, value, validity_days, group_id, expires_in_days, message,
                    created_at, updated_at
             FROM coupon_rules
             ORDER BY priority DESC, id ASC",
        )?;
        let rows = stmt.query_map([], coupon_rule_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn coupon_rule(&self, id: i64) -> anyhow::Result<Option<CouponRule>> {
        let conn = self.open()?;
        Ok(conn
            .query_row(
                "SELECT id, name, enabled, priority, min_score, max_score, min_balance,
                        max_balance, min_recharged, max_recharged, active_days_min,
                        active_days_max, created_days_min, created_days_max, require_active,
                        coupon_type, value, validity_days, group_id, expires_in_days, message,
                        created_at, updated_at
                 FROM coupon_rules WHERE id = ?1",
                [id],
                coupon_rule_from_row,
            )
            .optional()?)
    }

    pub fn create_coupon_rule(
        &self,
        input: &crate::coupons::CouponRuleInput,
    ) -> anyhow::Result<i64> {
        let conn = self.open()?;
        let now = now();
        conn.execute(
            "INSERT INTO coupon_rules
             (name, enabled, priority, min_score, max_score, min_balance, max_balance,
              min_recharged, max_recharged, active_days_min, active_days_max,
              created_days_min, created_days_max, require_active, coupon_type, value,
              validity_days, group_id, expires_in_days, message, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                     ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
            params![
                input.name.trim(),
                input.enabled as i64,
                input.priority,
                input.min_score,
                input.max_score,
                input.min_balance,
                input.max_balance,
                input.min_recharged,
                input.max_recharged,
                input.active_days_min,
                input.active_days_max,
                input.created_days_min,
                input.created_days_max,
                input.require_active as i64,
                input.coupon_type,
                input.value,
                input.validity_days,
                input.group_id,
                input.expires_in_days,
                input.message.trim(),
                now,
                now
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_coupon_rule(
        &self,
        id: i64,
        input: &crate::coupons::CouponRuleInput,
    ) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute(
            "UPDATE coupon_rules SET
               name = ?2, enabled = ?3, priority = ?4, min_score = ?5, max_score = ?6,
               min_balance = ?7, max_balance = ?8, min_recharged = ?9, max_recharged = ?10,
               active_days_min = ?11, active_days_max = ?12, created_days_min = ?13,
               created_days_max = ?14, require_active = ?15, coupon_type = ?16, value = ?17,
               validity_days = ?18, group_id = ?19, expires_in_days = ?20, message = ?21,
               updated_at = ?22
             WHERE id = ?1",
            params![
                id,
                input.name.trim(),
                input.enabled as i64,
                input.priority,
                input.min_score,
                input.max_score,
                input.min_balance,
                input.max_balance,
                input.min_recharged,
                input.max_recharged,
                input.active_days_min,
                input.active_days_max,
                input.created_days_min,
                input.created_days_max,
                input.require_active as i64,
                input.coupon_type,
                input.value,
                input.validity_days,
                input.group_id,
                input.expires_in_days,
                input.message.trim(),
                now()
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn delete_coupon_rule(&self, id: i64) -> anyhow::Result<bool> {
        let conn = self.open()?;
        let changed = conn.execute("DELETE FROM coupon_rules WHERE id = ?1", [id])?;
        Ok(changed > 0)
    }

    pub fn count_enabled_coupon_rules(&self) -> anyhow::Result<i64> {
        let conn = self.open()?;
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM coupon_rules WHERE enabled = 1",
            [],
            |row| row.get(0),
        )?)
    }

    pub fn count_senders(&self) -> anyhow::Result<i64> {
        let conn = self.open()?;
        Ok(conn.query_row("SELECT COUNT(*) FROM senders", [], |row| row.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::new(dir.path().join("test.db"));
        db.init().unwrap();
        (dir, db)
    }

    fn seed_parents(conn: &Connection) {
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, created_at)
             VALUES ('sender@hotmail.com', 'cid', 'tok', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recipients (email, created_at) VALUES ('to@example.com', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO templates (name, subject, body, created_at, updated_at)
             VALUES ('t', 's', 'b', 1, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO campaigns (name, template_id, sender_ids, created_at)
             VALUES ('c', 1, '[1]', 1)",
            [],
        )
        .unwrap();
    }

    #[test]
    fn ignore_dedupe_includes_recent_sent_recipients() {
        let (_dir, db) = temp_db();
        let conn = db.open().unwrap();
        seed_parents(&conn);
        conn.execute(
            "INSERT INTO recipient_groups (name, created_at) VALUES ('g', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recipient_group_members (group_id, recipient_id) VALUES (1, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE recipients SET state = 'sent', last_sent_at = ?1 WHERE id = 1",
            [now()],
        )
        .unwrap();
        drop(conn);

        assert!(db.eligible_recipients(30, 1, false).unwrap().is_empty());
        assert_eq!(db.eligible_recipients(30, 1, true).unwrap().len(), 1);
    }

    #[test]
    fn schema_is_created_and_check_blocks_multi_recipient() {
        let (_dir, db) = temp_db();
        let conn = db.open().unwrap();
        seed_parents(&conn);
        let bad = conn.execute(
            "INSERT INTO jobs (campaign_id, recipient_id, sender_id, to_email, subject, body, format, scheduled_at)
             VALUES (1, 1, 1, 'a@b.com,c@d.com', 's', 'b', 'text', 1)",
            [],
        );
        assert!(bad.is_err(), "CHECK 应该拦住多收件人");

        let good = conn.execute(
            "INSERT INTO jobs (campaign_id, recipient_id, sender_id, to_email, subject, body, format, scheduled_at)
             VALUES (1, 1, 1, 'a@b.com', 's', 'b', 'text', 1)",
            [],
        );
        assert!(good.is_ok());
    }

    #[test]
    fn import_does_not_overwrite_rotated_token_by_default() {
        let (_dir, db) = temp_db();
        let cred = Credential {
            email: "a@hotmail.com".into(),
            password: "pw".into(),
            client_id: "cid".into(),
            refresh_token: "old".into(),
        };
        let stats = db.import_credentials(&[cred.clone()], false).unwrap();
        assert_eq!(stats.added, 1);

        let mut rotated = cred.clone();
        rotated.refresh_token = "rotated-from-db".into();
        db.record_verify_ok(1, Some("new-token")).unwrap();

        let stats = db.import_credentials(&[rotated], false).unwrap();
        assert_eq!(stats.skipped, 1);
        let (_, _, token) = db.sender_secret(1).unwrap().unwrap();
        assert_eq!(token, "new-token");

        let stats = db.import_credentials(&[cred], true).unwrap();
        assert_eq!(stats.updated, 1);
        let (_, _, token) = db.sender_secret(1).unwrap().unwrap();
        assert_eq!(token, "old");
    }

    #[test]
    fn daily_reset_runs_once_per_date() {
        let (_dir, db) = temp_db();
        let conn = db.open().unwrap();
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, sent_today, created_at)
             VALUES ('a@hotmail.com', 'c', 't', 5, 1)",
            [],
        )
        .unwrap();
        drop(conn);

        assert!(db.reset_daily("2099-01-01").unwrap());
        assert_eq!(db.sender(1).unwrap().unwrap().sent_today, 0);

        let conn = db.open().unwrap();
        conn.execute("UPDATE senders SET sent_today = 3", []).unwrap();
        drop(conn);
        // 同一天不应重复清零
        assert!(!db.reset_daily("2099-01-01").unwrap());
        assert_eq!(db.sender(1).unwrap().unwrap().sent_today, 3);

        assert!(db.reset_daily("2099-01-02").unwrap());
        assert_eq!(db.sender(1).unwrap().unwrap().sent_today, 0);
    }

    #[test]
    fn send_ok_moves_cold_to_warming_and_counts() {
        let (_dir, db) = temp_db();
        let conn = db.open().unwrap();
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, created_at)
             VALUES ('a@hotmail.com', 'c', 't', 1)",
            [],
        )
        .unwrap();
        drop(conn);

        db.record_send_ok(1, 1_000.0).unwrap();
        let sender = db.sender(1).unwrap().unwrap();
        assert_eq!(sender.state, "warming");
        assert_eq!(sender.sent_today, 1);
        assert_eq!(sender.total_sent, 1);
        assert_eq!(sender.last_sent_at, 1_000.0);
        assert!(sender.last_error.is_empty());
    }

    #[test]
    fn maintenance_promotes_warm_and_expires_cooldown() {
        let (_dir, db) = temp_db();
        let now = now();
        let conn = db.open().unwrap();
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, state, warmup_started_at, created_at)
             VALUES ('warm@hotmail.com', 'c', 't', 'warming', ?1, 1)",
            [now - 8.0 * 86_400.0],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, state, last_throttled_at, created_at)
             VALUES ('cool@hotmail.com', 'c', 't', 'throttled', ?1, 1)",
            [now - 25.0 * 3600.0],
        )
        .unwrap();
        drop(conn);

        db.maintenance().unwrap();
        let warm = db.sender(1).unwrap().unwrap();
        assert_eq!(warm.state, "ready");
        assert_eq!(warm.day_quota, 8);
        let cool = db.sender(2).unwrap().unwrap();
        assert_eq!(cool.state, "ready");
        assert_eq!(cool.cooldown_remaining, 0);
    }

    #[test]
    fn restart_requeues_jobs_stuck_in_sending() {
        let (_dir, db) = temp_db();
        let conn = db.open().unwrap();
        seed_parents(&conn);
        conn.execute(
            "INSERT INTO jobs (campaign_id, recipient_id, sender_id, to_email, subject, body,
                               format, status, scheduled_at)
             VALUES (1, 1, 1, 'a@b.com', 's', 'b', 'text', 'sending', 1)",
            [],
        )
        .unwrap();
        drop(conn);

        assert_eq!(db.recover_sending_jobs().unwrap(), 1);
        let conn = db.open().unwrap();
        let (status, attempts): (String, i64) = conn
            .query_row(
                "SELECT status, attempts FROM jobs WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(status, "queued");
        assert_eq!(attempts, 1);
    }
}
