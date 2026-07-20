use crate::models::TokenSet;
use keyring::Entry;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

const SERVICE: &str = "calendar-goat";

#[derive(Error, Debug)]
pub enum KeyringError {
    #[error("keyring: {0}")]
    Keyring(String),
    #[error("serde: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Serialize, Deserialize)]
struct StoredTokens {
    access_token: String,
    refresh_token: Option<String>,
    expires_at: Option<i64>,
}

fn entry(account_id: &str) -> Result<Entry, KeyringError> {
    Entry::new(SERVICE, account_id).map_err(|e| KeyringError::Keyring(e.to_string()))
}

fn file_path(account_id: &str) -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("calendar-goat")
        .join("tokens")
        .join(format!("{account_id}.json"))
}

fn save_to_file(account_id: &str, tokens: &TokenSet) -> Result<(), KeyringError> {
    let path = file_path(account_id);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let stored = StoredTokens {
        access_token: tokens.access_token.clone(),
        refresh_token: tokens.refresh_token.clone(),
        expires_at: tokens.expires_at,
    };
    let json = serde_json::to_string(&stored)?;
    std::fs::write(&path, json)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn load_from_file(account_id: &str) -> Result<Option<TokenSet>, KeyringError> {
    let path = file_path(account_id);
    if !path.exists() {
        return Ok(None);
    }
    let json = std::fs::read_to_string(path)?;
    let stored: StoredTokens = serde_json::from_str(&json)?;
    Ok(Some(TokenSet {
        access_token: stored.access_token,
        refresh_token: stored.refresh_token,
        expires_at: stored.expires_at,
    }))
}

pub fn save_tokens(account_id: &str, tokens: &TokenSet) -> Result<(), KeyringError> {
    // Always persist to file so login works even if Secret Service fails/hangs.
    save_to_file(account_id, tokens)?;

    // Best-effort keyring (ignore errors)
    if let Ok(e) = entry(account_id) {
        let stored = StoredTokens {
            access_token: tokens.access_token.clone(),
            refresh_token: tokens.refresh_token.clone(),
            expires_at: tokens.expires_at,
        };
        if let Ok(json) = serde_json::to_string(&stored) {
            let _ = e.set_password(&json);
        }
    }
    Ok(())
}

pub fn load_tokens(account_id: &str) -> Result<Option<TokenSet>, KeyringError> {
    match entry(account_id) {
        Ok(e) => match e.get_password() {
            Ok(json) => {
                let stored: StoredTokens = serde_json::from_str(&json)?;
                return Ok(Some(TokenSet {
                    access_token: stored.access_token,
                    refresh_token: stored.refresh_token,
                    expires_at: stored.expires_at,
                }));
            }
            Err(keyring::Error::NoEntry) => {}
            Err(_) => {}
        },
        Err(_) => {}
    }
    load_from_file(account_id)
}

pub fn delete_tokens(account_id: &str) -> Result<(), KeyringError> {
    if let Ok(e) = entry(account_id) {
        let _ = e.delete_credential();
    }
    let path = file_path(account_id);
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}
