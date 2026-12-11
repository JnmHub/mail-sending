//! sub2api operations: balance snapshots, daily cost/profit, multiplier history.
//! Cost = decrease of upstream wallet balance; balance increases are top-ups.

use crate::{
    api::AppState,
    db::{self, OpsAccount, OpsDailyWallet, OpsManualCost, OpsWallet, OpsWalletSnapshot},
};
use chrono::{DateTime, Local, NaiveDate, TimeZone};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
    time::Duration,
};

const DEFAULT_INTERVAL_MINUTES: i64 = 5;
const MAX_INTERVAL_MINUTES: i64 = 1440;

#[derive(Debug, Clone, Serialize)]
pub struct OpsTotals {
    pub user_charge: f64,
    pub upstream_cost: f64,
    pub profit: f64,
    pub margin: f64,
    pub unknown_accounts: i64,
    pub unknown_user_charge: f64,
    pub known_rows: i64,
    pub partial_cost: f64,
    pub partial_rows: i64,
}
#[derive(Debug, Clone, Serialize)]
pub struct OpsRow {
    pub account_id: i64,
    pub account_name: String,
    pub platform: String,
    pub wallet_key: String,
    pub wallet_label: String,
    pub date: String,
    pub user_charge: f64,
    pub upstream_cost: Option<f64>,
    pub profit: Option<f64>,
    pub margin: Option<f64>,
    pub cost_source: String,
    pub multiplier: f64,
    pub balance: Option<f64>,
    pub currency: String,
    pub balance_status: String,
    pub manual_note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsReport {
    pub from: String,
    pub to: String,
    pub totals: OpsTotals,
    pub previous: Option<OpsTotals>,
    pub rows: Vec<OpsRow>,
    pub accounts: Vec<OpsAccountView>,
    pub wallets: Vec<OpsWalletView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsAccountView {
    pub account_id: i64,
    pub name: String,
    pub platform: String,
    pub wallet_key: String,
    pub multiplier: f64,
    pub balance: Option<f64>,
    pub currency: String,
    pub balance_status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsWalletView {
    pub wallet_key: String,
    pub label: String,
    pub site_url: String,
    pub accounts: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpsSampleReport {
    pub accounts: i64,
    pub wallets: i64,
    pub balances: i64,
    pub unknown_balances: i64,
    pub user_charges: i64,
    pub warnings: Vec<String>,
}

fn meta_i64(state: &AppState, key: &str, fallback: i64) -> i64 {
    state
        .db
        .meta_get(key)
        .ok()
        .flatten()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(fallback)
}

fn meta_f64(state: &AppState, key: &str, fallback: f64) -> f64 {
    state
        .db
        .meta_get(key)
        .ok()
        .flatten()
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(fallback)
}

pub fn sample_interval_minutes(state: &AppState) -> i64 {
    meta_i64(state, "ops_sample_interval_minutes", DEFAULT_INTERVAL_MINUTES)
        .clamp(1, MAX_INTERVAL_MINUTES)
}

pub fn set_sample_interval(state: &AppState, minutes: i64) -> anyhow::Result<i64> {
    let minutes = minutes.clamp(1, MAX_INTERVAL_MINUTES);
    state
        .db
        .meta_set("ops_sample_interval_minutes", &minutes.to_string())?;
    Ok(minutes)
}

pub const DEFAULT_FORCE_PROBE_MINUTES: i64 = 15;

pub fn force_probe_minutes(state: &AppState) -> i64 {
    meta_i64(state, "ops_force_probe_minutes", DEFAULT_FORCE_PROBE_MINUTES)
        .clamp(0, MAX_INTERVAL_MINUTES)
}

pub fn set_force_probe_minutes(state: &AppState, minutes: i64) -> anyhow::Result<i64> {
    let minutes = minutes.clamp(0, MAX_INTERVAL_MINUTES);
    state
        .db
        .meta_set("ops_force_probe_minutes", &minutes.to_string())?;
    Ok(minutes)
}

/// Merge all accounts and history of `source` into `target`.
pub fn merge_wallets(state: &AppState, target: &str, source: &str) -> Result<(), String> {
    let wallets = state.db.ops_wallets().map_err(|err| err.to_string())?;
    if !wallets.iter().any(|item| item.wallet_key == target)
        || !wallets.iter().any(|item| item.wallet_key == source)
    {
        return Err("wallet not found".to_string());
    }
    state
        .db
        .ops_merge_wallets(target, source)
        .map_err(|err| err.to_string())
}

/// Move one account into its own wallet so its balance is sampled independently.
pub fn split_account(state: &AppState, account_id: i64) -> Result<String, String> {
    let accounts = state.db.ops_accounts().map_err(|err| err.to_string())?;
    let account = accounts
        .iter()
        .find(|item| item.account_id == account_id)
        .ok_or_else(|| "account not found".to_string())?;
    let site_key = if account.site_url.trim().is_empty() {
        format!("account-{account_id}")
    } else {
        canonical_host(&account.site_url)
    };
    let key = format!(
        "w-{:016x}-s{}",
        fnv1a(&format!("{site_key}#{account_id}")),
        account_id
    );
    let label = format!("{site_key} · #{account_id}");
    state
        .db
        .ops_upsert_wallet(&key, &site_key, &label)
        .map_err(|err| err.to_string())?;
    state
        .db
        .ops_reassign_account_wallet(account_id, &key)
        .map_err(|err| err.to_string())?;
    // Keep manual splits stable: automatic merging must not undo them.
    state
        .db
        .ops_lock_wallet(&key)
        .map_err(|err| err.to_string())?;
    state
        .db
        .ops_delete_wallet_if_empty(&account.wallet_key)
        .map_err(|err| err.to_string())?;
    Ok(key)
}

pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        loop {
            let interval = sample_interval_minutes(&state);
            let last_attempt = meta_f64(&state, "ops_last_attempt_at", 0.0);
            if db::now() - last_attempt >= interval as f64 * 60.0 {
                let _ = state
                    .db
                    .meta_set("ops_last_attempt_at", &db::now().to_string());
                if let Err(err) = sample(&state).await {
                    let _ = state.db.meta_set("ops_last_error", &err);
                    tracing::warn!("sub2api ops sample failed: {err}");
                }
            }
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    });
}

fn sample_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

pub async fn sample(state: &AppState) -> Result<OpsSampleReport, String> {
    let _guard = sample_lock().lock().await;
    let base_url = state
        .db
        .meta_get("sub2api_base_url")
        .map_err(|err| err.to_string())?
        .unwrap_or_default();
    let api_key = state
        .db
        .meta_get("sub2api_admin_key")
        .map_err(|err| err.to_string())?
        .unwrap_or_default();
    if base_url.is_empty() || api_key.is_empty() {
        return Err("sub2api is not configured".to_string());
    }
    let accounts = fetch_accounts(state, &base_url, &api_key).await?;
    let mut warnings = Vec::new();
    let mut rate_map: HashMap<i64, RateInfo> = fetch_rates(state, &base_url, &api_key)
        .await?
        .into_iter()
        .map(|item| (item.account_id, item))
        .collect();

    // Cached probe snapshots can be hours or days old. Force a refresh for stale
    // accounts so balance grouping and cost deltas use current values.
    if refresh_stale_probes(state, &base_url, &api_key, &accounts, &rate_map, &mut warnings).await {
        if let Ok(rates) = fetch_rates(state, &base_url, &api_key).await {
            rate_map = rates
                .into_iter()
                .map(|item| (item.account_id, item))
                .collect();
        }
    }

    // Wallets that now report the same balance are the same upstream wallet; merge them
    // so cost is counted once. Manually split wallets are locked and left alone.
    if let Err(err) = merge_duplicate_wallets(state, &rate_map) {
        warnings.push(format!("wallet merge failed: {err}"));
    }

    let existing = state.db.ops_accounts().map_err(|err| err.to_string())?;
    let existing_map: HashMap<i64, OpsAccount> =
        existing.into_iter().map(|item| (item.account_id, item)).collect();

    // Wallet state: wallet_key -> (site_key, currency, latest balance, latest observed_at).
    let mut wallet_state: HashMap<String, (String, String, Option<f64>, f64)> = HashMap::new();
    // site_key -> wallet keys in creation order.
    let mut site_wallets: HashMap<String, Vec<String>> = HashMap::new();
    for account in existing_map.values() {
        if account.wallet_key.is_empty() {
            continue;
        }
        let site_key = canonical_host(&account.site_url);
        let entry = wallet_state
            .entry(account.wallet_key.clone())
            .or_insert_with(|| (site_key.clone(), account.currency.clone(), None, 0.0));
        if account.last_probe_at >= entry.3 {
            entry.1 = account.currency.clone();
            entry.2 = account.balance;
            entry.3 = account.last_probe_at;
        }
        let keys = site_wallets.entry(site_key).or_default();
        if !keys.contains(&account.wallet_key) {
            keys.push(account.wallet_key.clone());
        }
    }

    let mut wallet_balances: HashMap<String, Vec<(f64, String, f64, i64, String)>> =
        HashMap::new();

    for account in &accounts {
        let rate = rate_map.get(&account.account_id);
        let balance = rate.and_then(|item| item.balance);
        let currency = rate.map(|item| item.currency.clone()).unwrap_or_default();
        let observed_at = rate.map(|item| item.observed_at).unwrap_or(0.0);
        let status = rate
            .map(|item| item.status.clone())
            .unwrap_or_else(|| "unsupported".to_string());
        let multiplier = rate.map(|item| item.multiplier).unwrap_or(account.multiplier);
        let site_key = canonical_host(&account.site_url);
        let old = existing_map.get(&account.account_id);
        let wallet_key = old
            .filter(|item| !item.wallet_key.is_empty())
            .map(|item| item.wallet_key.clone())
            .unwrap_or_else(|| {
                assign_wallet(
                    &site_key,
                    balance,
                    &currency,
                    observed_at,
                    &mut wallet_state,
                    &mut site_wallets,
                )
            });

        if let Some(old) = old {
            if old.multiplier > 0.0
                && multiplier > 0.0
                && (old.multiplier - multiplier).abs() > 1e-9
            {
                let _ = state
                    .db
                    .ops_insert_multiplier_event(account.account_id, Some(old.multiplier), multiplier);
            }
        }

        // Refresh the wallet's known balance with this account's freshest observation.
        record_wallet_balance(
            &mut wallet_state,
            &wallet_key,
            &site_key,
            &currency,
            balance,
            observed_at,
        );

        let label = if site_key.is_empty() {
            format!("account #{}", account.account_id)
        } else if site_wallets
            .get(&site_key)
            .map(|keys| keys.len() > 1)
            .unwrap_or(false)
        {
            let index = site_wallets
                .get(&site_key)
                .and_then(|keys| keys.iter().position(|item| item == &wallet_key))
                .map(|value| value + 1)
                .unwrap_or(1);
            format!("{site_key} #{index}")
        } else {
            site_key.clone()
        };
        let _ = state
            .db
            .ops_upsert_wallet(&wallet_key, &site_key, &label);
        let _ = state.db.ops_upsert_account(
            account.account_id,
            &account.name,
            &account.platform,
            &account.site_url,
            &account.status,
            &wallet_key,
            multiplier,
            balance,
            &currency,
            &status,
            observed_at,
        );
        if let Some(value) = balance {
            wallet_balances.entry(wallet_key).or_default().push((
                value,
                currency,
                observed_at,
                account.account_id,
                rate.and_then(|item| item.received_at.clone()).unwrap_or_default(),
            ));
        }
    }

    let mut balances = 0i64;
    let mut wallets_seen = HashSet::new();
    for (wallet_key, values) in &wallet_balances {
        wallets_seen.insert(wallet_key.clone());
        balances += 1;
        let Some((balance, currency, observed_at, account_id, received_at)) =
            newest_balance(values, &mut warnings)
        else {
            continue;
        };
        let effective_at = if observed_at > 0.0 { observed_at } else { db::now() };
        let snapshot = OpsWalletSnapshot {
            wallet_key: wallet_key.clone(),
            observed_at: effective_at,
            balance,
            currency: currency.clone(),
            source_account_id: account_id,
            source_received_at: received_at,
        };
        let last = state
            .db
            .ops_last_wallet_snapshot(wallet_key)
            .map_err(|err| err.to_string())?;
        // Repeated/stale probes add no information.
        if let Some(last) = &last {
            if snapshot.observed_at <= last.observed_at + 1e-6 {
                continue;
            }
        }
        let date = local_date(effective_at);
        if last.is_none()
            || last
                .as_ref()
                .map(|item| item.currency == snapshot.currency)
                .unwrap_or(true)
        {
            state
                .db
                .ops_insert_wallet_snapshot(&snapshot)
                .map_err(|err| err.to_string())?;
        }
        let (mut cost, mut topup, mut level) = (0.0, 0.0, 0i64);
        if let Some(last) = last {
            if last.currency == snapshot.currency {
                let delta = last.balance - snapshot.balance;
                if delta > 1e-9 {
                    cost = delta;
                } else if delta < -1e-9 {
                    topup = -delta;
                }
            }
            let start = start_of_day(snapshot.observed_at);
            // A sample before midnight gives a full-day baseline; otherwise the day is partial.
            level = if last.observed_at > 0.0 && last.observed_at < start {
                2
            } else {
                1
            };
        }
        state
            .db
            .ops_add_daily_wallet(wallet_key, &date, cost, topup, level, 1)
            .map_err(|err| err.to_string())?;
        if cost > 0.0 {
            let _ = state.db.ops_insert_balance_event(
                wallet_key,
                snapshot.observed_at,
                &date,
                "consume",
                cost,
                snapshot.balance,
            );
        } else if topup > 0.0 {
            let _ = state.db.ops_insert_balance_event(
                wallet_key,
                snapshot.observed_at,
                &date,
                "topup",
                topup,
                snapshot.balance,
            );
        }
    }

    let unknown_balances = accounts
        .iter()
        .filter(|item| {
            rate_map
                .get(&item.account_id)
                .map(|rate| rate.balance.is_none())
                .unwrap_or(true)
        })
        .count() as i64;

    let mut user_charges = 0i64;
    if !accounts.is_empty() {
        match fetch_today_charges(state, &base_url, &api_key, &accounts).await {
            Ok(charges) => {
                let date = local_date(db::now());
                for account in &accounts {
                    let value = charges.get(&account.account_id).copied().unwrap_or(0.0);
                    state
                        .db
                        .ops_upsert_daily_account(
                            account.account_id,
                            &date,
                            &account.platform,
                            value,
                        )
                        .map_err(|err| err.to_string())?;
                    user_charges += 1;
                }
            }
            Err(err) => warnings.push(format!("today charges fetch failed: {err}")),
        }
    }

    let _ = state.db.meta_set("ops_last_sample_at", &db::now().to_string());
    let _ = state.db.meta_set("ops_last_error", "");
    let _ = state.db.meta_set(
        "ops_last_sample_report",
        &serde_json::to_string(&json!({
            "accounts": accounts.len(),
            "wallets": wallets_seen.len(),
            "balances": balances,
            "unknown_balances": unknown_balances,
            "user_charges": user_charges,
        }))
        .unwrap_or_default(),
    );
    Ok(OpsSampleReport {
        accounts: accounts.len() as i64,
        wallets: wallets_seen.len() as i64,
        balances,
        unknown_balances,
        user_charges,
        warnings,
    })
}

fn stale_probe_ids(
    accounts: &[Sub2Account],
    rate_map: &HashMap<i64, RateInfo>,
    stale_before: f64,
) -> Vec<i64> {
    let mut ids: Vec<i64> = accounts
        .iter()
        .filter(|account| account.status == "active")
        .filter(|account| match rate_map.get(&account.account_id) {
            None => true,
            Some(rate) => rate.status != "unsupported" && rate.observed_at < stale_before,
        })
        .map(|account| account.account_id)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Probe upstream balances on demand instead of waiting for sub2api's own schedule.
/// Only stale accounts are refreshed, and at most once per configured interval.
async fn refresh_stale_probes(
    state: &AppState,
    base_url: &str,
    api_key: &str,
    accounts: &[Sub2Account],
    rate_map: &HashMap<i64, RateInfo>,
    warnings: &mut Vec<String>,
) -> bool {
    let minutes = force_probe_minutes(state);
    if minutes == 0 {
        return false;
    }
    let now = db::now();
    let last = meta_f64(state, "ops_last_force_probe_at", 0.0);
    if now - last < minutes as f64 * 60.0 {
        return false;
    }
    let stale_after = now - minutes as f64 * 60.0;
    let ids = stale_probe_ids(accounts, rate_map, stale_after);
    if ids.is_empty() {
        return false;
    }

    let _ = state
        .db
        .meta_set("ops_last_force_probe_at", &now.to_string());
    let url = format!(
        "{}/api/v1/admin/accounts/upstream-billing-probe/batch",
        base_url.trim_end_matches('/')
    );
    let mut failed = 0i64;
    for chunk in ids.chunks(20) {
        let response = state
            .http
            .post(&url)
            .header("x-api-key", api_key)
            .timeout(Duration::from_secs(60))
            .json(&json!({ "account_ids": chunk }))
            .send()
            .await;
        match response {
            Ok(response) => {
                let status = response.status();
                if !status.is_success() {
                    failed += chunk.len() as i64;
                    if failed <= 5 {
                        warnings.push(format!("force probe HTTP {}", status.as_u16()));
                    }
                }
            }
            Err(err) => {
                failed += chunk.len() as i64;
                if failed <= 5 {
                    warnings.push(format!("force probe failed: {err}"));
                }
            }
        }
    }
    tracing::info!(
        "ops force-probed {} stale accounts ({} failed)",
        ids.len(),
        failed
    );
    true
}

/// Merge wallets on the same site that currently report the same balance.
/// A manually split wallet is locked and skipped.
fn merge_duplicate_wallets(
    state: &AppState,
    rate_map: &HashMap<i64, RateInfo>,
) -> anyhow::Result<()> {
    let accounts = state.db.ops_accounts()?;
    let wallets = state.db.ops_wallets()?;
    let locks: HashSet<String> = state.db.ops_wallet_locks()?.into_iter().collect();
    let mut counts: HashMap<String, i64> = HashMap::new();
    let mut created: HashMap<String, f64> = HashMap::new();
    for wallet in &wallets {
        created.insert(wallet.wallet_key.clone(), wallet.created_at);
    }
    let mut latest: HashMap<String, (String, String, f64, f64)> = HashMap::new();
    for account in &accounts {
        *counts.entry(account.wallet_key.clone()).or_insert(0) += 1;
        let Some(rate) = rate_map.get(&account.account_id) else {
            continue;
        };
        let Some(balance) = rate.balance else {
            continue;
        };
        let site = canonical_host(&account.site_url);
        let entry = latest.entry(account.wallet_key.clone()).or_insert_with(|| {
            (site, rate.currency.clone(), balance, rate.observed_at)
        });
        if rate.observed_at >= entry.3 {
            entry.1 = rate.currency.clone();
            entry.2 = balance;
            entry.3 = rate.observed_at;
        }
    }

    let mut groups: HashMap<(String, String), Vec<(f64, String)>> = HashMap::new();
    for (key, (site, currency, balance, _)) in &latest {
        if site.is_empty() {
            continue;
        }
        groups
            .entry((site.clone(), currency.clone()))
            .or_default()
            .push((*balance, key.clone()));
    }

    let mut merges: Vec<(String, String)> = Vec::new();
    for (_, mut items) in groups {
        if items.len() < 2 {
            continue;
        }
        items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut clusters: Vec<Vec<(f64, String)>> = Vec::new();
        let mut current: Vec<(f64, String)> = Vec::new();
        for item in items {
            if let Some(last) = current.last() {
                let tolerance =
                    (last.0.abs().max(item.0.abs()) * 0.0005).max(0.01);
                if (item.0 - last.0).abs() > tolerance {
                    clusters.push(std::mem::take(&mut current));
                }
            }
            current.push(item);
        }
        if !current.is_empty() {
            clusters.push(current);
        }
        for cluster in clusters {
            if cluster.len() < 2 {
                continue;
            }
            if cluster
                .iter()
                .all(|(balance, _)| balance.abs() < 0.01)
            {
                // Several wallets at zero cannot be told apart by balance.
                continue;
            }
            if cluster.iter().any(|(_, key)| locks.contains(key)) {
                continue;
            }
            let primary = cluster
                .iter()
                .max_by(|a, b| {
                    counts
                        .get(&a.1)
                        .copied()
                        .unwrap_or(0)
                        .cmp(&counts.get(&b.1).copied().unwrap_or(0))
                        .then_with(|| {
                            created
                                .get(&b.1)
                                .copied()
                                .unwrap_or(0.0)
                                .partial_cmp(&created.get(&a.1).copied().unwrap_or(0.0))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                })
                .map(|(_, key)| key.clone());
            let Some(primary) = primary else {
                continue;
            };
            for (_, key) in &cluster {
                if key != &primary {
                    merges.push((primary.clone(), key.clone()));
                }
            }
        }
    }

    if merges.is_empty() {
        return Ok(());
    }
    for (target, source) in &merges {
        state.db.ops_merge_wallets(target, source)?;
    }
    tracing::info!("ops merged {} duplicate wallets", merges.len());
    Ok(())
}

fn canonical_host(url: &str) -> String {
    let value = url.trim().to_lowercase();
    if value.is_empty() {
        return String::new();
    }
    let without_scheme = value
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(value.as_str());
    let host_port = without_scheme.split('/').next().unwrap_or(without_scheme);
    let host = host_port.rsplit('@').next().unwrap_or(host_port);
    let host = host
        .strip_suffix(":443")
        .or_else(|| host.strip_suffix(":80"))
        .unwrap_or(host);
    host.trim_start_matches("www.")
        .trim_start_matches("api.")
        .to_string()
}

fn fnv1a(value: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in value.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Pick an existing wallet on the same site whose last balance is close enough,
/// otherwise create a new one. Same site + same balance fingerprint => same wallet.
fn assign_wallet(
    site_key: &str,
    balance: Option<f64>,
    currency: &str,
    observed_at: f64,
    wallet_state: &mut HashMap<String, (String, String, Option<f64>, f64)>,
    site_wallets: &mut HashMap<String, Vec<String>>,
) -> String {
    if site_key.is_empty() {
        return new_wallet_key(site_key, site_wallets);
    }
    let keys = site_wallets.get(site_key).cloned().unwrap_or_default();
    // Accounts without a readable balance cannot be distinguished; attach them to the
    // site's primary wallet instead of creating an empty cost bucket.
    if balance.is_none() {
        if let Some(key) = keys.first() {
            return key.clone();
        }
        return new_wallet_key(site_key, site_wallets);
    }
    if let Some(value) = balance {
        let mut best: Option<(f64, String)> = None;
        for key in &keys {
            if let Some((_, candidate_currency, Some(candidate_balance), candidate_at)) =
                wallet_state.get(key)
            {
                if candidate_currency == currency || candidate_currency.is_empty() {
                    let tolerance =
                        (value.abs().max(candidate_balance.abs()) * 0.02).max(0.05);
                    let distance = (*candidate_balance - value).abs();
                    // Only compare against a balance observed around the same time; a stale
                    // snapshot may have drifted a lot without a top-up.
                    let stale = *candidate_at > 0.0
                        && observed_at > 0.0
                        && (observed_at - *candidate_at).abs() > 24.0 * 3600.0;
                    if !stale
                        && distance <= tolerance
                        && best.as_ref().map(|item| distance < item.0).unwrap_or(true)
                    {
                        best = Some((distance, key.clone()));
                    }
                }
            }
        }
        if let Some((_, key)) = best {
            record_wallet_balance(
                wallet_state,
                &key,
                site_key,
                currency,
                balance,
                observed_at,
            );
            return key;
        }
    }
    let key = new_wallet_key(site_key, site_wallets);
    record_wallet_balance(wallet_state, &key, site_key, currency, balance, observed_at);
    key
}

fn record_wallet_balance(
    wallet_state: &mut HashMap<String, (String, String, Option<f64>, f64)>,
    key: &str,
    site_key: &str,
    currency: &str,
    balance: Option<f64>,
    observed_at: f64,
) {
    let entry = wallet_state.entry(key.to_string()).or_insert_with(|| {
        (
            site_key.to_string(),
            currency.to_string(),
            None,
            0.0,
        )
    });
    if observed_at >= entry.3 && (balance.is_some() || entry.2.is_none()) {
        entry.1 = currency.to_string();
        entry.2 = balance;
        entry.3 = observed_at;
    }
}

fn new_wallet_key(site_key: &str, site_wallets: &mut HashMap<String, Vec<String>>) -> String {
    let keys = site_wallets.entry(site_key.to_string()).or_default();
    let base = format!("w-{:016x}", fnv1a(site_key));
    let mut key = base.clone();
    let mut index = 1;
    while keys.iter().any(|item| item == &key) {
        index += 1;
        key = format!("{base}-{index}");
    }
    keys.push(key.clone());
    key
}

/// Use the freshest observation among accounts sharing a wallet.
fn newest_balance(
    values: &[(f64, String, f64, i64, String)],
    _warnings: &mut Vec<String>,
) -> Option<(f64, String, f64, i64, String)> {
    values
        .iter()
        .max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
        .cloned()
}

#[derive(Debug, Clone)]
struct Sub2Account {
    account_id: i64,
    name: String,
    platform: String,
    status: String,
    site_url: String,
    multiplier: f64,
}

#[derive(Debug, Clone)]
struct RateInfo {
    account_id: i64,
    multiplier: f64,
    balance: Option<f64>,
    currency: String,
    status: String,
    observed_at: f64,
    received_at: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct Envelope<T> {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    message: String,
    data: Option<T>,
}

async fn admin_get(
    state: &AppState,
    base_url: &str,
    api_key: &str,
    path: &str,
) -> Result<Value, String> {
    let url = format!("{}{}", base_url.trim_end_matches('/'), path);
    let response = state
        .http
        .get(&url)
        .header("x-api-key", api_key)
        .send()
        .await
        .map_err(|err| format!("request {path} failed: {err}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|err| format!("read {path} failed: {err}"))?;
    if !status.is_success() {
        return Err(format!(
            "{path} HTTP {}: {}",
            status.as_u16(),
            body.chars().take(200).collect::<String>()
        ));
    }
    let envelope: Envelope<Value> =
        serde_json::from_str(&body).map_err(|err| format!("parse {path} failed: {err}"))?;
    if envelope.code != 0 {
        return Err(format!("{path} returned {}: {}", envelope.code, envelope.message));
    }
    envelope.data.ok_or_else(|| format!("{path} missing data"))
}

async fn fetch_accounts(
    state: &AppState,
    base_url: &str,
    api_key: &str,
) -> Result<Vec<Sub2Account>, String> {
    let mut out = Vec::new();
    for page in 1..=100 {
        let value = admin_get(
            state,
            base_url,
            api_key,
            &format!("/api/v1/admin/accounts?page={page}&page_size=100"),
        )
        .await?;
        let items = value
            .get("items")
            .and_then(|item| item.as_array())
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            break;
        }
        for item in &items {
            let Some(account_id) = item.get("id").and_then(|value| value.as_i64()) else {
                continue;
            };
            let credentials = item.get("credentials").cloned().unwrap_or(Value::Null);
            let site_url = credentials
                .get("base_url")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .trim()
                .trim_end_matches('/')
                .to_lowercase();
            let multiplier = item
                .get("extra")
                .and_then(|value| value.get("cost_multiplier"))
                .and_then(|value| value.as_f64())
                .or_else(|| item.get("rate_multiplier").and_then(|value| value.as_f64()))
                .unwrap_or(0.0);
            out.push(Sub2Account {
                account_id,
                name: item
                    .get("name")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string(),
                platform: item
                    .get("platform")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string(),
                status: item
                    .get("status")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string(),
                site_url,
                multiplier,
            });
        }
        let pages = value
            .get("pages")
            .and_then(|value| value.as_i64())
            .unwrap_or(page);
        if page >= pages || items.len() < 100 {
            break;
        }
    }
    Ok(out)
}

async fn fetch_rates(
    state: &AppState,
    base_url: &str,
    api_key: &str,
) -> Result<Vec<RateInfo>, String> {
    let mut out = Vec::new();
    for page in 1..=100 {
        let value = admin_get(
            state,
            base_url,
            api_key,
            &format!("/api/v1/admin/accounts/upstream-billing-rates?page={page}&page_size=100"),
        )
        .await?;
        let items = value
            .get("items")
            .and_then(|item| item.as_array())
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            break;
        }
        for item in &items {
            let Some(account_id) = item.get("account_id").and_then(|value| value.as_i64()) else {
                continue;
            };
            let multiplier = item
                .get("cost_multiplier")
                .and_then(|value| value.as_f64())
                .or_else(|| {
                    item.get("snapshot")
                        .and_then(|value| value.get("data"))
                        .and_then(|value| value.get("effective_rate_multiplier"))
                        .and_then(|value| value.as_f64())
                })
                .unwrap_or(0.0);
            let snapshot = item.get("snapshot").cloned().unwrap_or(Value::Null);
            let status = snapshot
                .get("status")
                .and_then(|value| value.as_str())
                .unwrap_or("unsupported")
                .to_string();
            let balance_obj = snapshot.get("balance").cloned().unwrap_or(Value::Null);
            let balance_status = balance_obj
                .get("status")
                .and_then(|value| value.as_str())
                .unwrap_or(&status)
                .to_string();
            let data = balance_obj.get("data").cloned().unwrap_or(Value::Null);
            let balance = data.get("remaining").and_then(|value| value.as_f64());
            let currency = data
                .get("unit")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string();
            let received_at = snapshot
                .get("received_at")
                .and_then(|value| value.as_str())
                .map(str::to_string);
            let observed_at = received_at
                .as_deref()
                .and_then(parse_time)
                .unwrap_or(0.0);
            out.push(RateInfo {
                account_id,
                multiplier,
                balance,
                currency,
                status: balance_status,
                observed_at,
                received_at,
            });
        }
        let pages = value
            .get("pages")
            .and_then(|value| value.as_i64())
            .unwrap_or(page);
        if page >= pages || items.len() < 100 {
            break;
        }
    }
    Ok(out)
}

async fn fetch_today_charges(
    state: &AppState,
    base_url: &str,
    api_key: &str,
    accounts: &[Sub2Account],
) -> Result<HashMap<i64, f64>, String> {
    let ids: Vec<i64> = accounts.iter().map(|item| item.account_id).collect();
    let url = format!(
        "{}/api/v1/admin/accounts/today-stats/batch",
        base_url.trim_end_matches('/')
    );
    let response = state
        .http
        .post(&url)
        .header("x-api-key", api_key)
        .json(&json!({ "account_ids": ids }))
        .send()
        .await
        .map_err(|err| format!("request today stats failed: {err}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|err| format!("read today stats failed: {err}"))?;
    if !status.is_success() {
        return Err(format!(
            "today stats HTTP {}: {}",
            status.as_u16(),
            body.chars().take(200).collect::<String>()
        ));
    }
    let envelope: Envelope<Value> =
        serde_json::from_str(&body).map_err(|err| format!("parse today stats failed: {err}"))?;
    if envelope.code != 0 {
        return Err(format!(
            "today stats returned {}: {}",
            envelope.code, envelope.message
        ));
    }
    let mut out = HashMap::new();
    if let Some(stats) = envelope.data.as_ref().and_then(|value| value.get("stats")) {
        if let Some(map) = stats.as_object() {
            for (key, value) in map {
                if let Ok(account_id) = key.parse::<i64>() {
                    let user_cost = value
                        .get("user_cost")
                        .and_then(|item| item.as_f64())
                        .or_else(|| value.get("cost").and_then(|item| item.as_f64()))
                        .unwrap_or(0.0);
                    out.insert(account_id, user_cost);
                }
            }
        }
    }
    Ok(out)
}

fn parse_time(value: &str) -> Option<f64> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|time| time.timestamp() as f64)
}

fn local_date(seconds: f64) -> String {
    DateTime::from_timestamp(seconds as i64, 0)
        .map(|time| time.with_timezone(&Local).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| Local::now().format("%Y-%m-%d").to_string())
}

fn start_of_day(seconds: f64) -> f64 {
    DateTime::from_timestamp(seconds as i64, 0)
        .map(|time| {
            let local = time.with_timezone(&Local);
            local
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .and_then(|value| Local.from_local_datetime(&value).single())
                .map(|value| value.timestamp() as f64)
                .unwrap_or(0.0)
        })
        .unwrap_or(0.0)
}

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn prev_day(date: &str) -> Option<String> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()
        .map(|date| (date - chrono::Duration::days(1)).format("%Y-%m-%d").to_string())
}

pub fn today_string() -> String {
    today()
}

pub fn report(
    state: &AppState,
    from: &str,
    to: &str,
    platform: &str,
    account_id: i64,
    include_unknown: bool,
) -> Result<OpsReport, String> {
    build_report(state, from, to, platform, account_id, include_unknown, true)
}

fn build_report(
    state: &AppState,
    from: &str,
    to: &str,
    platform: &str,
    account_id: i64,
    include_unknown: bool,
    with_previous: bool,
) -> Result<OpsReport, String> {
    let accounts = state.db.ops_accounts().map_err(|err| err.to_string())?;
    let wallets = state.db.ops_wallets().map_err(|err| err.to_string())?;
    let daily_accounts = state
        .db
        .ops_daily_accounts(from, to)
        .map_err(|err| err.to_string())?;
    let daily_wallets = state
        .db
        .ops_daily_wallets(from, to)
        .map_err(|err| err.to_string())?;
    let manual = state
        .db
        .ops_manual_costs(from, to)
        .map_err(|err| err.to_string())?;
    let wallet_map: HashMap<String, OpsWallet> = wallets
        .iter()
        .cloned()
        .map(|item| (item.wallet_key.clone(), item))
        .collect();
    let mut wallet_counts: HashMap<String, i64> = HashMap::new();
    for account in &accounts {
        *wallet_counts.entry(account.wallet_key.clone()).or_insert(0) += 1;
    }
    let filtered_accounts: Vec<OpsAccount> = accounts
        .iter()
        .filter(|item| {
            (platform.is_empty() || item.platform == platform)
                && (account_id <= 0 || item.account_id == account_id)
        })
        .cloned()
        .collect();
    let account_map: HashMap<i64, OpsAccount> = filtered_accounts
        .iter()
        .cloned()
        .map(|item| (item.account_id, item))
        .collect();
    let manual_map: HashMap<(i64, String), OpsManualCost> = manual
        .iter()
        .cloned()
        .map(|item| ((item.account_id, item.date.clone()), item))
        .collect();

    let mut rows: HashMap<(String, i64), OpsRow> = HashMap::new();
    let mut charges: HashMap<(String, i64), f64> = HashMap::new();
    for item in &daily_accounts {
        // Charge is kept for every account so shared-wallet cost can be split across all
        // members; filtering only affects which rows are returned.
        charges.insert((item.date.clone(), item.account_id), item.user_charge);
    }
    for ((date, id), charge) in &charges {
        let Some(account) = account_map.get(id) else {
            continue;
        };
        rows.insert(
            (date.clone(), *id),
            base_row(account, date, *charge, wallet_map.get(&account.wallet_key)),
        );
    }

    let mut wallet_days: HashMap<(String, String), OpsDailyWallet> = HashMap::new();
    for item in daily_wallets {
        wallet_days.insert((item.wallet_key.clone(), item.date.clone()), item);
    }
    for ((wallet_key, date), day) in &wallet_days {
        // Allocate across every account of the wallet, then only emit filtered rows.
        let members: Vec<&OpsAccount> = accounts
            .iter()
            .filter(|item| &item.wallet_key == wallet_key)
            .collect();
        if members.is_empty() {
            continue;
        }
        let manual_sum: f64 = members
            .iter()
            .filter_map(|item| manual_map.get(&(item.account_id, date.clone())))
            .map(|item| item.cost)
            .sum();
        let remaining = if day.level > 0 {
            (day.cost - manual_sum).max(0.0)
        } else {
            0.0
        };
        let cost_source = if day.level >= 2 {
            "balance"
        } else {
            "balance_partial"
        };
        let non_manual: Vec<&&OpsAccount> = members
            .iter()
            .filter(|item| !manual_map.contains_key(&(item.account_id, date.clone())))
            .collect();
        let share_sum: f64 = non_manual
            .iter()
            .map(|item| charges.get(&(date.clone(), item.account_id)).copied().unwrap_or(0.0))
            .sum();
        let share_count = non_manual.len().max(1) as f64;
        let mut costs: HashMap<i64, (Option<f64>, &'static str)> = HashMap::new();
        for account in &members {
            let key = (date.clone(), account.account_id);
            if let Some(manual) = manual_map.get(&(account.account_id, date.clone())) {
                costs.insert(account.account_id, (Some(manual.cost), "manual"));
            } else if day.level > 0 {
                let share = charges.get(&key).copied().unwrap_or(0.0);
                let allocated = if share_sum > 0.0 {
                    remaining * share / share_sum
                } else {
                    remaining / share_count
                };
                costs.insert(account.account_id, (Some(allocated), cost_source));
            } else {
                costs.insert(account.account_id, (None, "unknown"));
            }
        }
        if day.level > 0 && non_manual.is_empty() && remaining > 0.0 && !members.is_empty() {
            let extra = remaining / members.len() as f64;
            for account in &members {
                if let Some((Some(cost), _)) = costs.get_mut(&account.account_id) {
                    *cost += extra;
                }
            }
        }
        for account in &members {
            if !account_map.contains_key(&account.account_id) {
                continue;
            }
            let key = (date.clone(), account.account_id);
            let user_charge = charges.get(&key).copied().unwrap_or(0.0);
            let (cost, source) = costs
                .get(&account.account_id)
                .cloned()
                .unwrap_or((None, "unknown"));
            let mut row = rows
                .remove(&key)
                .unwrap_or_else(|| base_row(account, date, user_charge, wallet_map.get(wallet_key)));
            row.upstream_cost = cost;
            row.cost_source = source.to_string();
            if let Some(cost) = cost {
                row.profit = Some(user_charge - cost);
                row.margin = if user_charge > 0.0 {
                    Some((user_charge - cost) / user_charge * 100.0)
                } else {
                    None
                };
            }
            if let Some(manual) = manual_map.get(&(account.account_id, date.clone())) {
                row.manual_note = manual.note.clone();
            }
            rows.insert(key, row);
        }
    }

    for ((id, date), manual) in &manual_map {
        if !account_map.contains_key(id) {
            continue;
        }
        let key = (date.clone(), *id);
        let account = &account_map[id];
        let mut row = rows.remove(&key).unwrap_or_else(|| {
            base_row(
                account,
                date,
                charges.get(&key).copied().unwrap_or(0.0),
                wallet_map.get(&account.wallet_key),
            )
        });
        row.upstream_cost = Some(manual.cost);
        row.cost_source = "manual".to_string();
        row.profit = Some(row.user_charge - manual.cost);
        row.margin = if row.user_charge > 0.0 {
            Some((row.user_charge - manual.cost) / row.user_charge * 100.0)
        } else {
            None
        };
        row.manual_note = manual.note.clone();
        rows.insert(key, row);
    }

    let mut rows: Vec<OpsRow> = rows.into_values().collect();
    rows.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then(a.platform.cmp(&b.platform))
            .then(a.account_name.cmp(&b.account_name))
    });
    let totals = totals_from_rows(&rows);
    if !include_unknown {
        rows.retain(|row| row.upstream_cost.is_some());
    }
    let previous = if from == to && with_previous {
        prev_day(to).map(|date| {
            build_report(state, &date, &date, platform, account_id, false, false)
                .map(|item| item.totals)
                .unwrap_or(OpsTotals {
                    user_charge: 0.0,
                    upstream_cost: 0.0,
                    profit: 0.0,
                    margin: 0.0,
                    unknown_accounts: 0,
                    unknown_user_charge: 0.0,
                    known_rows: 0,
                    partial_cost: 0.0,
                    partial_rows: 0,
                })
        })
    } else {
        None
    };
    Ok(OpsReport {
        from: from.to_string(),
        to: to.to_string(),
        totals,
        previous,
        rows,
        accounts: filtered_accounts
            .into_iter()
            .map(|item| OpsAccountView {
                account_id: item.account_id,
                name: item.name,
                platform: item.platform,
                wallet_key: item.wallet_key,
                multiplier: item.multiplier,
                balance: item.balance,
                currency: item.currency,
                balance_status: item.balance_status,
            })
            .collect(),
        wallets: wallets
            .into_iter()
            .map(|item| OpsWalletView {
                wallet_key: item.wallet_key.clone(),
                label: item.label,
                site_url: item.site_url,
                accounts: wallet_counts.get(&item.wallet_key).copied().unwrap_or(0),
            })
            .collect(),
    })
}

fn base_row(
    account: &OpsAccount,
    date: &str,
    user_charge: f64,
    wallet: Option<&OpsWallet>,
) -> OpsRow {
    OpsRow {
        account_id: account.account_id,
        account_name: account.name.clone(),
        platform: account.platform.clone(),
        wallet_key: account.wallet_key.clone(),
        wallet_label: wallet.map(|item| item.label.clone()).unwrap_or_default(),
        date: date.to_string(),
        user_charge,
        upstream_cost: None,
        profit: None,
        margin: None,
        cost_source: "unknown".to_string(),
        multiplier: account.multiplier,
        balance: account.balance,
        currency: account.currency.clone(),
        balance_status: account.balance_status.clone(),
        manual_note: String::new(),
    }
}

fn totals_from_rows(rows: &[OpsRow]) -> OpsTotals {
    let mut totals = OpsTotals {
        user_charge: 0.0,
        upstream_cost: 0.0,
        profit: 0.0,
        margin: 0.0,
        unknown_accounts: 0,
        unknown_user_charge: 0.0,
        known_rows: 0,
        partial_cost: 0.0,
        partial_rows: 0,
    };
    let mut unknown_ids = HashSet::new();
    for row in rows {
        if let Some(cost) = row.upstream_cost {
            totals.user_charge += row.user_charge;
            totals.upstream_cost += cost;
            totals.known_rows += 1;
            if row.cost_source == "balance_partial" {
                totals.partial_cost += cost;
                totals.partial_rows += 1;
            }
        } else if row.user_charge > 0.0 {
            totals.unknown_user_charge += row.user_charge;
            unknown_ids.insert(row.account_id);
        }
    }
    totals.unknown_accounts = unknown_ids.len() as i64;
    totals.profit = totals.user_charge - totals.upstream_cost;
    totals.margin = if totals.user_charge > 0.0 {
        totals.profit / totals.user_charge * 100.0
    } else {
        0.0
    };
    totals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::AppState;
    use crate::db::Db;

    fn state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::new(dir.path().join("ops.db"));
        db.init().unwrap();
        let conn = db.open().unwrap();
        conn.execute_batch(
            "INSERT INTO ops_wallets (wallet_key, site_url, label, created_at, last_seen_at)
             VALUES ('w1', 'https://a', 'w1', 1, 1), ('w2', 'https://b', 'w2', 1, 1);
             INSERT INTO ops_accounts
               (account_id, name, platform, site_url, status, wallet_key, multiplier,
                balance, currency, balance_status, last_probe_at, updated_at)
             VALUES
               (1, 'a1', 'openai', 'https://a', 'active', 'w1', 0.8, 100, 'CNY', 'ok', 1, 1),
               (2, 'a2', 'openai', 'https://a', 'active', 'w1', 0.8, 100, 'CNY', 'ok', 1, 1),
               (4, 'a4', 'anthropic', 'https://a', 'active', 'w1', 0.8, 100, 'CNY', 'ok', 1, 1),
               (3, 'a3', 'deepseek', 'https://b', 'active', 'w2', 0.1, NULL, '', 'unsupported', 0, 1);",
        )
        .unwrap();
        drop(conn);
        (dir, AppState::new(db))
    }

    fn seed_day(state: &AppState) {
        state
            .db
            .ops_upsert_daily_account(1, "2026-12-10", "openai", 60.0)
            .unwrap();
        state
            .db
            .ops_upsert_daily_account(2, "2026-12-10", "openai", 40.0)
            .unwrap();
        state
            .db
            .ops_upsert_daily_account(3, "2026-12-10", "deepseek", 10.0)
            .unwrap();
        state
            .db
            .ops_add_daily_wallet("w1", "2026-12-10", 50.0, 0.0, 2, 2)
            .unwrap();
    }

    #[test]
    fn shared_wallet_cost_is_counted_once_and_allocated() {
        let (_dir, state) = state();
        seed_day(&state);
        let report = report(&state, "2026-12-10", "2026-12-10", "", 0, true).unwrap();
        assert!((report.totals.user_charge - 100.0).abs() < 1e-9);
        assert!((report.totals.upstream_cost - 50.0).abs() < 1e-9);
        assert!((report.totals.profit - 50.0).abs() < 1e-9);
        assert_eq!(report.totals.unknown_accounts, 1);
        assert!((report.totals.unknown_user_charge - 10.0).abs() < 1e-9);
        let row1 = report.rows.iter().find(|row| row.account_id == 1).unwrap();
        let row2 = report.rows.iter().find(|row| row.account_id == 2).unwrap();
        assert!((row1.upstream_cost.unwrap() - 30.0).abs() < 1e-9);
        assert!((row2.upstream_cost.unwrap() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn manual_cost_fills_unknown_and_participates() {
        let (_dir, state) = state();
        seed_day(&state);
        state
            .db
            .ops_set_manual_cost(3, "2026-12-10", 8.0, "manual")
            .unwrap();
        let report = report(&state, "2026-12-10", "2026-12-10", "", 0, true).unwrap();
        assert_eq!(report.totals.unknown_accounts, 0);
        assert!((report.totals.user_charge - 110.0).abs() < 1e-9);
        assert!((report.totals.upstream_cost - 58.0).abs() < 1e-9);
        assert!((report.totals.profit - 52.0).abs() < 1e-9);
        let row3 = report.rows.iter().find(|row| row.account_id == 3).unwrap();
        assert_eq!(row3.cost_source, "manual");
    }

    #[test]
    fn platform_filter_reallocates_selected_accounts() {
        let (_dir, state) = state();
        seed_day(&state);
        let report = report(&state, "2026-12-10", "2026-12-10", "openai", 0, true).unwrap();
        assert!((report.totals.user_charge - 100.0).abs() < 1e-9);
        assert!((report.totals.upstream_cost - 50.0).abs() < 1e-9);
        assert_eq!(report.totals.unknown_accounts, 0);
    }

    #[test]
    fn partial_day_cost_is_counted_and_flagged() {
        let (_dir, state) = state();
        state
            .db
            .ops_upsert_daily_account(1, "2026-12-10", "openai", 20.0)
            .unwrap();
        state
            .db
            .ops_add_daily_wallet("w1", "2026-12-10", 10.0, 0.0, 1, 3)
            .unwrap();
        let report = report(&state, "2026-12-10", "2026-12-10", "", 1, true).unwrap();
        let row = report.rows.iter().find(|row| row.account_id == 1).unwrap();
        assert_eq!(row.cost_source, "balance_partial");
        assert!((row.upstream_cost.unwrap() - 10.0).abs() < 1e-9);
        assert!((report.totals.partial_cost - 10.0).abs() < 1e-9);
        assert_eq!(report.totals.partial_rows, 1);
        assert!((report.totals.profit - 10.0).abs() < 1e-9);
    }

    #[test]
    fn merge_wallets_moves_accounts_and_history() {
        let (_dir, state) = state();
        state
            .db
            .ops_upsert_daily_account(3, "2026-12-10", "deepseek", 5.0)
            .unwrap();
        state
            .db
            .ops_add_daily_wallet("w2", "2026-12-10", 4.0, 0.0, 2, 1)
            .unwrap();
        state
            .db
            .ops_add_daily_wallet("w1", "2026-12-10", 1.0, 0.0, 2, 1)
            .unwrap();
        merge_wallets(&state, "w1", "w2").unwrap();
        let accounts = state.db.ops_accounts().unwrap();
        assert_eq!(
            accounts
                .iter()
                .find(|item| item.account_id == 3)
                .unwrap()
                .wallet_key,
            "w1"
        );
        let days = state.db.ops_daily_wallets("2026-12-10", "2026-12-10").unwrap();
        let day = days.iter().find(|item| item.wallet_key == "w1").unwrap();
        assert!((day.cost - 5.0).abs() < 1e-9);
        assert!(days.iter().all(|item| item.wallet_key != "w2"));
    }

    #[test]
    fn split_account_moves_only_that_account() {
        let (_dir, state) = state();
        let key = split_account(&state, 2).unwrap();
        let accounts = state.db.ops_accounts().unwrap();
        assert_eq!(
            accounts
                .iter()
                .find(|item| item.account_id == 2)
                .unwrap()
                .wallet_key,
            key
        );
        assert_eq!(
            accounts
                .iter()
                .find(|item| item.account_id == 1)
                .unwrap()
                .wallet_key,
            "w1"
        );
    }

    #[test]
    fn platform_filter_allocates_shared_wallet_by_all_members() {
        let (_dir, state) = state();
        seed_day(&state);
        state
            .db
            .ops_upsert_daily_account(4, "2026-12-10", "anthropic", 40.0)
            .unwrap();
        let filtered = report(&state, "2026-12-10", "2026-12-10", "openai", 0, true).unwrap();
        // 50 split across 60/40/40 charge => 21.43 + 14.29 for the two openai accounts.
        let expected = 50.0 * 100.0 / 140.0;
        assert!(
            (filtered.totals.upstream_cost - expected).abs() < 1e-9,
            "cost={}",
            filtered.totals.upstream_cost
        );
        let row1 = filtered.rows.iter().find(|row| row.account_id == 1).unwrap();
        assert!((row1.upstream_cost.unwrap() - 50.0 * 60.0 / 140.0).abs() < 1e-9);
        assert!(filtered.rows.iter().all(|row| row.account_id != 4));
        // The anthropic row consumes the rest of the wallet cost but is filtered out.
        let full = report(&state, "2026-12-10", "2026-12-10", "", 0, true).unwrap();
        assert!((full.totals.user_charge - 140.0).abs() < 1e-9);
        assert!((full.totals.upstream_cost - 50.0).abs() < 1e-9);
        assert!((full.totals.unknown_user_charge - 10.0).abs() < 1e-9);
    }

    #[test]
    fn stale_probe_ids_skip_fresh_unsupported_and_inactive() {
        let account = |id: i64, status: &str| Sub2Account {
            account_id: id,
            name: String::new(),
            platform: "openai".to_string(),
            status: status.to_string(),
            site_url: "https://a".to_string(),
            multiplier: 0.0,
        };
        let accounts = vec![
            account(1, "active"),
            account(2, "active"),
            account(3, "active"),
            account(4, "inactive"),
        ];
        let rate = |id: i64, status: &str, observed: f64| RateInfo {
            account_id: id,
            multiplier: 0.0,
            balance: Some(1.0),
            currency: "USD".to_string(),
            status: status.to_string(),
            observed_at: observed,
            received_at: None,
        };
        let mut rates = HashMap::new();
        rates.insert(1, rate(1, "ok", 100.0));
        rates.insert(2, rate(2, "unsupported", 50.0));
        rates.insert(3, rate(3, "ok", 500.0));
        let ids = stale_probe_ids(&accounts, &rates, 200.0);
        assert_eq!(ids, vec![1]);
    }

    #[test]
    fn duplicate_balance_wallets_merge_unless_locked() {
        let (_dir, state) = state();
        let conn = state.db.open().unwrap();
        conn.execute_batch(
            "INSERT INTO ops_wallets (wallet_key, site_url, label, created_at, last_seen_at)
             VALUES ('w3', 'a', 'w3', 2, 2), ('w4', 'a', 'w4', 3, 3);
             INSERT INTO ops_accounts
               (account_id, name, platform, site_url, status, wallet_key, multiplier,
                balance, currency, balance_status, last_probe_at, updated_at)
             VALUES
               (5, 'a5', 'openai', 'https://a', 'active', 'w3', 0.8, 100, 'CNY', 'ok', 1, 1),
               (6, 'a6', 'openai', 'https://a', 'active', 'w4', 0.8, 100, 'CNY', 'ok', 1, 1);",
        )
        .unwrap();
        drop(conn);
        let rate = |id: i64| RateInfo {
            account_id: id,
            multiplier: 0.8,
            balance: Some(100.0),
            currency: "CNY".to_string(),
            status: "ok".to_string(),
            observed_at: 1_000.0,
            received_at: None,
        };
        let mut rates = HashMap::new();
        rates.insert(1, rate(1));
        rates.insert(5, rate(5));
        rates.insert(6, rate(6));
        merge_duplicate_wallets(&state, &rates).unwrap();
        let wallet_of = |id: i64| {
            state
                .db
                .ops_accounts()
                .unwrap()
                .into_iter()
                .find(|item| item.account_id == id)
                .unwrap()
                .wallet_key
        };
        // w1 has more accounts than w3, so both 5 and 6 join w1.
        assert_eq!(wallet_of(5), "w1");
        assert_eq!(wallet_of(6), "w1");

        // A locked wallet is left alone even when its balance matches.
        let conn = state.db.open().unwrap();
        conn.execute_batch(
            "INSERT INTO ops_wallets (wallet_key, site_url, label, created_at, last_seen_at)
             VALUES ('w5', 'a', 'w5', 4, 4);
             INSERT INTO ops_accounts
               (account_id, name, platform, site_url, status, wallet_key, multiplier,
                balance, currency, balance_status, last_probe_at, updated_at)
             VALUES
               (7, 'a7', 'openai', 'https://a', 'active', 'w5', 0.8, 100, 'CNY', 'ok', 1, 1);",
        )
        .unwrap();
        drop(conn);
        state.db.ops_lock_wallet("w5").unwrap();
        let mut rates = HashMap::new();
        rates.insert(1, rate(1));
        rates.insert(7, rate(7));
        merge_duplicate_wallets(&state, &rates).unwrap();
        assert_eq!(wallet_of(7), "w5");
    }

    #[test]
    fn meta_f64_reads_float_timestamps() {
        let (_dir, state) = state();
        state
            .db
            .meta_set("ops_last_force_probe_at", "1796991035.646262")
            .unwrap();
        let value = meta_f64(&state, "ops_last_force_probe_at", 0.0);
        assert!((value - 1796991035.646262).abs() < 1e-6);
        // The integer parser must not silently return the fallback for a float string.
        assert_eq!(meta_i64(&state, "ops_last_force_probe_at", -1), -1);
    }

    #[test]
    fn canonical_host_normalizes_common_variants() {        assert_eq!(canonical_host("https://API.Riyuexy.cc/v1/"), "riyuexy.cc");
        assert_eq!(
            canonical_host("https://www.aresaicode.com/"),
            "aresaicode.com"
        );
        assert_eq!(canonical_host("http://127.0.0.1:8789"), "127.0.0.1:8789");
        assert_eq!(canonical_host("https://aipro.hk.cn:443"), "aipro.hk.cn");
        assert_eq!(canonical_host(""), "");
    }

    #[test]
    fn wallet_clustering_merges_same_site_close_balances() {
        let mut state: HashMap<String, (String, String, Option<f64>, f64)> = HashMap::new();
        let mut sites: HashMap<String, Vec<String>> = HashMap::new();
        let a = assign_wallet("zako.abq.asia", Some(100.0), "USD", 1000.0, &mut state, &mut sites);
        // 0.3% drift on the same site and wallet.
        let b = assign_wallet("zako.abq.asia", Some(99.7), "USD", 2000.0, &mut state, &mut sites);
        assert_eq!(a, b);
        // A clearly different wallet on the same site stays separate.
        let c = assign_wallet("zako.abq.asia", Some(50.0), "USD", 2000.0, &mut state, &mut sites);
        assert_ne!(a, c);
        // A different site never merges into this wallet.
        let d = assign_wallet("other.site", Some(100.0), "USD", 2000.0, &mut state, &mut sites);
        assert_ne!(a, d);
    }
}
