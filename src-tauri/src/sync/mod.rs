mod google;
mod ics;
pub mod microsoft;
mod mock;

pub use google::sync_google_account;
pub use ics::{normalize_ics_url, sync_ics_account};
pub use microsoft::sync_microsoft_account;
pub use mock::seed_mock_data;

use crate::auth::{load_tokens, refresh_access_token, save_tokens};
use crate::db::Database;
use crate::models::{AppConfig, Provider, SyncResult, TokenSet};
use chrono::{Duration, Utc};
use parking_lot::Mutex;
use std::sync::Arc;

pub fn ensure_access_token(
    db: &Database,
    account_id: &str,
    provider: &Provider,
    config: &AppConfig,
) -> Result<String, String> {
    let tokens = load_tokens(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tokens não encontrados — reconecte a conta".to_string())?;

    let needs_refresh = tokens
        .expires_at
        .map(|exp| exp < Utc::now().timestamp() + 60)
        .unwrap_or(false);

    if !needs_refresh {
        return Ok(tokens.access_token);
    }

    let refresh = tokens
        .refresh_token
        .ok_or_else(|| "refresh token ausente — reconecte a conta".to_string())?;

    let oauth_cfg = crate::auth::OAuthConfig {
        google_client_id: config.google_client_id.clone(),
        google_client_secret: config.google_client_secret.clone(),
        microsoft_client_id: config.microsoft_client_id.clone(),
        microsoft_tenant_id: config.microsoft_tenant_id.clone(),
    };

    match refresh_access_token(provider, &oauth_cfg, &refresh) {
        Ok(new_tokens) => {
            save_tokens(account_id, &new_tokens).map_err(|e| e.to_string())?;
            db.set_account_needs_reauth(account_id, false)
                .map_err(|e| e.to_string())?;
            Ok(new_tokens.access_token)
        }
        Err(e) => {
            let _ = db.set_account_needs_reauth(account_id, true);
            Err(e.to_string())
        }
    }
}

pub fn sync_all(
    db: Arc<Mutex<Database>>,
    config: &AppConfig,
) -> Result<SyncResult, String> {
    if config.use_mock_data {
        let db = db.lock();
        seed_mock_data(&db)?;
        return Ok(SyncResult {
            accounts_synced: 3,
            events_upserted: 12,
            errors: vec![],
        });
    }

    let accounts = {
        let db = db.lock();
        db.list_accounts().map_err(|e| e.to_string())?
    };

    let window_start = (Utc::now() - Duration::days(60)).to_rfc3339();
    let window_end = (Utc::now() + Duration::days(60)).to_rfc3339();

    let mut accounts_synced = 0usize;
    let mut events_upserted = 0usize;
    let mut errors = Vec::new();

    for account in accounts.into_iter().filter(|a| a.enabled) {
        let result = match account.provider {
            Provider::Google => {
                let token = {
                    let db = db.lock();
                    ensure_access_token(&db, &account.id, &account.provider, config)
                };
                match token {
                    Ok(t) => {
                        let db = db.lock();
                        sync_google_account(&db, &account, &t, &window_start, &window_end)
                    }
                    Err(e) => Err(e),
                }
            }
            Provider::Microsoft => {
                let token = {
                    let db = db.lock();
                    ensure_access_token(&db, &account.id, &account.provider, config)
                };
                match token {
                    Ok(t) => {
                        let db = db.lock();
                        sync_microsoft_account(&db, &account, &t, &window_start, &window_end)
                    }
                    Err(e) => Err(e),
                }
            }
            Provider::Ics => {
                let db = db.lock();
                sync_ics_account(&db, &account, &window_start, &window_end)
            }
        };

        match result {
            Ok(n) => {
                accounts_synced += 1;
                events_upserted += n;
            }
            Err(e) => errors.push(format!("{}: {e}", account.email)),
        }
    }

    Ok(SyncResult {
        accounts_synced,
        events_upserted,
        errors,
    })
}

pub fn store_new_tokens(account_id: &str, tokens: &TokenSet) -> Result<(), String> {
    save_tokens(account_id, tokens).map_err(|e| e.to_string())
}
