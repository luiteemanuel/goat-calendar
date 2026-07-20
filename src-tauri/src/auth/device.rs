use crate::models::TokenSet;
use serde::Deserialize;
use std::collections::HashMap;
use std::thread;
use std::time::Duration;
use thiserror::Error;

const SCOPE: &str = "offline_access User.Read Calendars.Read openid profile email";

#[derive(Error, Debug)]
pub enum DeviceError {
    #[error("{0}")]
    Message(String),
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLoginPending {
    /// Código curto que o usuário digita no browser.
    pub user_code: String,
    /// Código interno para trocar pelo token (não mostrar).
    pub device_code: String,
    pub verification_uri: String,
    pub message: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    #[serde(default)]
    message: Option<String>,
    expires_in: u64,
    interval: Option<u64>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    error: Option<String>,
    error_description: Option<String>,
}

fn authority(tenant_id: Option<&str>) -> String {
    let t = tenant_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("common");
    format!("https://login.microsoftonline.com/{t}/oauth2/v2.0")
}

pub fn microsoft_token_url(tenant_id: Option<&str>) -> String {
    format!("{}/token", authority(tenant_id))
}

/// Passo 1: pede o código ao Microsoft e devolve imediatamente (pra UI mostrar).
pub fn microsoft_device_begin(
    client_id: &str,
    tenant_id: Option<&str>,
) -> Result<DeviceLoginPending, DeviceError> {
    let device_url = format!("{}/devicecode", authority(tenant_id));
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| DeviceError::Message(format!("http client: {e}")))?;
    let mut form = HashMap::new();
    form.insert("client_id", client_id);
    form.insert("scope", SCOPE);

    let resp = client.post(&device_url).form(&form).send().map_err(|e| {
        if e.is_timeout() {
            DeviceError::Message(
                "timeout ao falar com a Microsoft (20s). Confira a rede e tente de novo.".into(),
            )
        } else {
            DeviceError::Http(e)
        }
    })?;
    if !resp.status().is_success() {
        let body = resp.text().unwrap_or_default();
        let hint = if body.contains("AADSTS50059") {
            "\n\nApp Entra está como “My organization only”. Em Contas, cole também o Directory (tenant) ID."
        } else {
            ""
        };
        return Err(DeviceError::Message(format!("device code failed: {body}{hint}")));
    }
    let dc: DeviceCodeResponse = resp.json()?;
    Ok(DeviceLoginPending {
        user_code: dc.user_code,
        device_code: dc.device_code,
        verification_uri: dc.verification_uri.clone(),
        message: dc.message.unwrap_or_else(|| {
            format!("Abra {} e digite o código", dc.verification_uri)
        }),
        expires_in: dc.expires_in,
        interval: dc.interval.unwrap_or(5).max(1),
    })
}

/// Passo 2: espera o usuário autorizar no browser e troca pelo token.
pub fn microsoft_device_poll(
    client_id: &str,
    tenant_id: Option<&str>,
    device_code: &str,
    expires_in: u64,
    interval: u64,
) -> Result<TokenSet, DeviceError> {
    let token_url = microsoft_token_url(tenant_id);
    let client = reqwest::blocking::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(expires_in.max(60));
    let mut wait = interval.max(1);

    loop {
        if std::time::Instant::now() > deadline {
            return Err(DeviceError::Message(
                "tempo esgotado para o login Microsoft".into(),
            ));
        }
        thread::sleep(Duration::from_secs(wait));

        let mut token_form = HashMap::new();
        token_form.insert("client_id", client_id);
        token_form.insert(
            "grant_type",
            "urn:ietf:params:oauth:grant-type:device_code",
        );
        token_form.insert("device_code", device_code);

        let token_resp = client.post(&token_url).form(&token_form).send()?;
        let body: TokenResponse = token_resp.json()?;
        if let Some(access) = body.access_token {
            let expires_at = body
                .expires_in
                .map(|s| chrono::Utc::now().timestamp() + s);
            return Ok(TokenSet {
                access_token: access,
                refresh_token: body.refresh_token,
                expires_at,
            });
        }
        match body.error.as_deref() {
            Some("authorization_pending") => continue,
            Some("slow_down") => {
                wait += 2;
                continue;
            }
            Some("expired_token") => {
                return Err(DeviceError::Message("código expirado — tente de novo".into()));
            }
            Some("access_denied") => {
                return Err(DeviceError::Message("login cancelado".into()));
            }
            Some(other) => {
                return Err(DeviceError::Message(
                    body.error_description
                        .unwrap_or_else(|| other.to_string()),
                ));
            }
            None => {
                return Err(DeviceError::Message(
                    "resposta inesperada do token Microsoft".into(),
                ));
            }
        }
    }
}
