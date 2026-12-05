use crate::credentials::Credential;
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
}

#[derive(Debug, Default, Serialize)]
pub struct ImportStats {
    pub total: usize,
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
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
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            conn.execute_batch(include_str!("../migrations/001_init.sql"))?;
            conn.execute_batch("PRAGMA user_version = 1;")?;
        }
        Ok(())
    }

    pub fn list_senders(&self) -> anyhow::Result<Vec<SenderDto>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare(
            "SELECT id, email, display_name, state, day_quota, sent_today, total_sent,
                    (refresh_token <> '') AS has_token, last_error, last_sent_at, last_throttled_at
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
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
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
                let existed = exists
                    .query_row([&cred.email], |row| row.get::<_, i64>(0))
                    .optional()?
                    .is_some();
                let changed = stmt.execute(params![
                    cred.email,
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
}
