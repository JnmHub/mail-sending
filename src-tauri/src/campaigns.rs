//! 容量预估与队列生成（规范 §15.1 / §15.2 / §17.2）。

use crate::{
    db::{self, CampaignDto, Db, NewJob, TemplateDto},
    templates::{self, RenderData},
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SenderCapacity {
    pub email: String,
    pub quota: i64,
    pub used: i64,
    pub left: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Estimate {
    pub capacity_today: i64,
    pub days_needed: i64,
    pub per_sender: Vec<SenderCapacity>,
    pub warnings: Vec<String>,
}

pub fn estimate(
    db: &Db,
    sender_ids: &[i64],
    per_sender_cap: i64,
    recipient_count: i64,
) -> Result<Estimate, String> {
    let mut capacity = 0;
    let mut per_sender = Vec::new();

    for id in sender_ids {
        let sender = db
            .sender(*id)
            .map_err(|err| err.to_string())?
            .ok_or_else(|| format!("发件账号 {id} 不存在"))?;
        if !sender.enabled
            || sender.state == "dead"
            || sender.state == "blocked"
            || sender.state == "throttled"
        {
            continue;
        }
        let platform_left = (sender.day_quota - sender.sent_today).max(0);
        let left = platform_left.min(per_sender_cap);
        capacity += left;
        per_sender.push(SenderCapacity {
            email: sender.email,
            quota: sender.day_quota,
            used: sender.sent_today,
            left,
        });
    }

    let mut warnings = Vec::new();
    if capacity == 0 {
        warnings.push("当前可用容量为 0：检查账号状态、冷却和配额".to_string());
    }
    let days_needed = if recipient_count <= capacity {
        1
    } else if capacity > 0 {
        (recipient_count + capacity - 1) / capacity
    } else {
        99
    };
    if days_needed > 7 && capacity > 0 {
        warnings.push(format!(
            "需要 {days_needed} 天才能发完，建议补充账号或降低单账号配额"
        ));
    }

    Ok(Estimate {
        capacity_today: capacity,
        days_needed,
        per_sender,
        warnings,
    })
}

pub fn build_jobs(
    db: &Db,
    campaign: &CampaignDto,
    template: &TemplateDto,
    dedupe_days: i64,
) -> Result<usize, String> {
    let senders: Vec<_> = campaign
        .sender_ids
        .iter()
        .filter_map(|id| db.sender(*id).ok().flatten())
        .filter(|sender| {
            sender.enabled && sender.state != "dead" && sender.state != "blocked"
        })
        .collect();
    if senders.is_empty() {
        return Err("没有可用的发件账号".to_string());
    }

    let recipients = db
        .eligible_recipients(dedupe_days, campaign.group_id)
        .map_err(|err| err.to_string())?;
    if recipients.is_empty() {
        return Err("没有可发送的收件人（可能都发过或已在队列中）".to_string());
    }

    let now = db::now();
    let jobs: Vec<NewJob> = recipients
        .iter()
        .enumerate()
        .map(|(index, recipient)| {
            let sender = &senders[index % senders.len()];
            let data = RenderData::new(
                &recipient.email,
                &recipient.name,
                &template.display_name,
            );
            NewJob {
                campaign_id: campaign.id,
                recipient_id: recipient.id,
                sender_id: sender.id,
                from_name: template.display_name.clone(),
                to_email: recipient.email.clone(),
                subject: templates::render(&template.subject, &data),
                body: templates::render(&template.body, &data),
                format: template.format.clone(),
                scheduled_at: now,
            }
        })
        .collect();

    db.insert_jobs(&jobs).map_err(|err| err.to_string())?;
    db.set_campaign_total(campaign.id, jobs.len() as i64)
        .map_err(|err| err.to_string())?;
    Ok(jobs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn temp_db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::new(dir.path().join("test.db"));
        db.init().unwrap();
        (dir, db)
    }

    fn seed(db: &Db) {
        let conn = db.open().unwrap();
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, day_quota, sent_today, created_at)
             VALUES ('a@hotmail.com', 'c', 't', 4, 1, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, day_quota, sent_today, created_at)
             VALUES ('b@hotmail.com', 'c', 't', 4, 0, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO templates (name, display_name, format, subject, body, created_at, updated_at)
             VALUES ('t', '团队', 'text', 'Hi {{name}}', 'Body {{email}}', 1, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recipients (email, name, created_at) VALUES ('r1@example.com', 'R1', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recipients (email, name, created_at) VALUES ('r2@example.com', '', 1)",
            [],
        )
        .unwrap();
    }

    #[test]
    fn estimates_from_platform_and_business_quota() {
        let (_dir, db) = temp_db();
        seed(&db);
        let estimate = estimate(&db, &[1, 2], 2, 5).unwrap();
        // 账号 1: min(3,2)=2；账号 2: min(4,2)=2
        assert_eq!(estimate.capacity_today, 4);
        assert_eq!(estimate.days_needed, 2);
        assert_eq!(estimate.per_sender.len(), 2);
    }

    #[test]
    fn builds_one_job_per_recipient_with_snapshot() {
        let (_dir, db) = temp_db();
        seed(&db);
        let template = db.template(1).unwrap().unwrap();
        let id = db
            .create_campaign("c", 1, &[1, 2], 2, 3.0, 5, 45.0, 0)
            .unwrap();
        let campaign = db.campaign(id).unwrap().unwrap();
        let count = build_jobs(&db, &campaign, &template, 30).unwrap();
        assert_eq!(count, 2);

        let jobs = db.list_jobs(id, 10).unwrap();
        assert_eq!(jobs.len(), 2);
        for job in &jobs {
            assert!(!job.to_email.contains(','));
            assert_eq!(job.format, "text");
            assert_eq!(job.from_name, "团队");
        }
        let rendered: Vec<_> = jobs.iter().map(|job| job.subject.as_str()).collect();
        assert!(rendered.contains(&"Hi R1"));
        assert!(rendered.contains(&"Hi r2"));
    }
}
