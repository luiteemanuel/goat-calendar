use crate::models::{Provider, TokenSet};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use thiserror::Error;
use url::Url;

const GOOGLE_AUTH: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN: &str = "https://oauth2.googleapis.com/token";

/// Porta fixa do callback Google (loopback).
pub const OAUTH_CALLBACK_PORT: u16 = 17432;
/// Preferir 127.0.0.1 no redirect (evita IPv6 localhost).
pub const OAUTH_REDIRECT_URI: &str = "http://127.0.0.1:17432/callback";

#[derive(Error, Debug)]
pub enum OAuthError {
    #[error("{0}")]
    Message(String),
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
}

#[derive(Clone)]
pub struct OAuthConfig {
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub microsoft_client_id: Option<String>,
    pub microsoft_tenant_id: Option<String>,
}

fn pkce_pair() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(hasher.finalize());
    (verifier, challenge)
}

fn random_state() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn build_google_auth_url(
    client_id: &str,
    redirect_uri: &str,
    challenge: &str,
    state: &str,
) -> String {
    let mut url = Url::parse(GOOGLE_AUTH).unwrap();
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair(
            "scope",
            "https://www.googleapis.com/auth/calendar.readonly email profile openid",
        )
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", state);
    url.to_string()
}

fn build_microsoft_auth_url(
    client_id: &str,
    tenant_id: Option<&str>,
    redirect_uri: &str,
    challenge: &str,
    state: &str,
) -> String {
    let tenant = tenant_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("common");
    let auth = format!(
        "https://login.microsoftonline.com/{tenant}/oauth2/v2.0/authorize"
    );
    let mut url = Url::parse(&auth).unwrap();
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", redirect_uri)
        .append_pair(
            "scope",
            "offline_access User.Read Calendars.Read openid profile email",
        )
        .append_pair("response_mode", "query")
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", state)
        .append_pair("prompt", "select_account");
    url.to_string()
}

fn http_client() -> Result<reqwest::blocking::Client, OAuthError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| OAuthError::Message(format!("http client: {e}")))
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
}

pub fn exchange_code(
    provider: &Provider,
    config: &OAuthConfig,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<TokenSet, OAuthError> {
    let client = http_client()?;
    let ms_token_url;
    let (token_url, client_id) = match provider {
        Provider::Google => (
            GOOGLE_TOKEN,
            config
                .google_client_id
                .as_deref()
                .ok_or_else(|| OAuthError::Message("GOOGLE_CLIENT_ID não configurado".into()))?,
        ),
        Provider::Microsoft => {
            ms_token_url = crate::auth::device::microsoft_token_url(
                config.microsoft_tenant_id.as_deref(),
            );
            (
                ms_token_url.as_str(),
                config
                    .microsoft_client_id
                    .as_deref()
                    .ok_or_else(|| {
                        OAuthError::Message("MICROSOFT_CLIENT_ID não configurado".into())
                    })?,
            )
        }
        Provider::Ics => {
            return Err(OAuthError::Message(
                "ICS não usa OAuth — adicione o feed em Contas".into(),
            ));
        }
    };

    let mut form = HashMap::new();
    form.insert("client_id", client_id);
    form.insert("code", code);
    form.insert("redirect_uri", redirect_uri);
    form.insert("grant_type", "authorization_code");
    form.insert("code_verifier", code_verifier);
    // Web exige secret. Desktop (installed) é cliente público — só PKCE.
    // Se o secret estiver salvo e for inválido, limpe-o em Contas / reimporte o JSON Desktop.
    if matches!(provider, Provider::Google) {
        if let Some(secret) = config.google_client_secret.as_deref() {
            if !secret.is_empty() {
                form.insert("client_secret", secret);
            }
        }
    }

    let resp = client.post(token_url).form(&form).send()?;
    if !resp.status().is_success() {
        let body = resp.text().unwrap_or_default();
        let hint = if body.contains("client_secret is missing") {
            "\n\nCliente Google tipo Web: cole o Client Secret — ou Importar JSON Desktop em Contas."
        } else if body.contains("client_secret") || body.contains("invalid_client") {
            "\n\nClient ID/Secret não batem. Em Contas: Importar JSON do Google (Desktop) — o secret do JSON Web antigo não serve."
        } else {
            ""
        };
        return Err(OAuthError::Message(format!(
            "token exchange failed: {body}{hint}"
        )));
    }
    let tokens: TokenResponse = resp.json()?;
    let expires_at = tokens
        .expires_in
        .map(|s| chrono::Utc::now().timestamp() + s);
    Ok(TokenSet {
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        expires_at,
    })
}

pub fn refresh_access_token(
    provider: &Provider,
    config: &OAuthConfig,
    refresh_token: &str,
) -> Result<TokenSet, OAuthError> {
    let client = reqwest::blocking::Client::new();
    let ms_token_url;
    let (token_url, client_id) = match provider {
        Provider::Google => (
            GOOGLE_TOKEN,
            config
                .google_client_id
                .as_deref()
                .ok_or_else(|| OAuthError::Message("GOOGLE_CLIENT_ID não configurado".into()))?,
        ),
        Provider::Microsoft => {
            ms_token_url = crate::auth::device::microsoft_token_url(
                config.microsoft_tenant_id.as_deref(),
            );
            (
                ms_token_url.as_str(),
                config
                    .microsoft_client_id
                    .as_deref()
                    .ok_or_else(|| {
                        OAuthError::Message("MICROSOFT_CLIENT_ID não configurado".into())
                    })?,
            )
        }
        Provider::Ics => {
            return Err(OAuthError::Message(
                "ICS não usa OAuth — adicione o feed em Contas".into(),
            ));
        }
    };

    let mut form = HashMap::new();
    form.insert("client_id", client_id);
    form.insert("refresh_token", refresh_token);
    form.insert("grant_type", "refresh_token");
    if matches!(provider, Provider::Google) {
        if let Some(secret) = config.google_client_secret.as_deref() {
            if !secret.is_empty() {
                form.insert("client_secret", secret);
            }
        }
    }

    let resp = client.post(token_url).form(&form).send()?;
    if !resp.status().is_success() {
        let body = resp.text().unwrap_or_default();
        return Err(OAuthError::Message(format!("refresh failed: {body}")));
    }
    let tokens: TokenResponse = resp.json()?;
    let expires_at = tokens
        .expires_in
        .map(|s| chrono::Utc::now().timestamp() + s);
    Ok(TokenSet {
        access_token: tokens.access_token,
        refresh_token: tokens
            .refresh_token
            .or_else(|| Some(refresh_token.to_string())),
        expires_at,
    })
}

fn handle_callback_stream(mut stream: TcpStream, expected_state: &str) -> Result<String, String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok();
    let mut buf = [0u8; 8192];
    let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let first = req.lines().next().unwrap_or("");
    // GET /callback?code=...&state=... HTTP/1.1
    let path = first.split_whitespace().nth(1).unwrap_or("/");
    let url = format!("http://127.0.0.1{path}");
    let u = Url::parse(&url).map_err(|e| e.to_string())?;
    let pairs: HashMap<_, _> = u.query_pairs().into_owned().collect();
    if let Some(err) = pairs.get("error") {
        let html = "<html><body style='font-family:sans-serif;padding:2rem'><h2>Calendar Goat</h2><p>Falha no login.</p></body></html>";
        let _ = write_http_response(&mut stream, html);
        return Err(pairs
            .get("error_description")
            .cloned()
            .unwrap_or_else(|| err.clone()));
    }
    let code = pairs
        .get("code")
        .cloned()
        .ok_or_else(|| "código OAuth ausente".to_string())?;
    let state = pairs
        .get("state")
        .cloned()
        .ok_or_else(|| "state ausente".to_string())?;
    if state != expected_state {
        let html = "<html><body style='font-family:sans-serif;padding:2rem'><h2>Calendar Goat</h2><p>State inválido.</p></body></html>";
        let _ = write_http_response(&mut stream, html);
        return Err("state OAuth inválido".into());
    }
    let html = "<html><body style='font-family:sans-serif;padding:2rem;background:#f7fbfa;color:#0b3d4a'><h2>Calendar Goat</h2><p>Login concluído. Pode fechar esta aba e voltar ao app.</p></body></html>";
    let _ = write_http_response(&mut stream, html);
    Ok(code)
}

fn write_http_response(stream: &mut TcpStream, body: &str) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(resp.as_bytes())?;
    Ok(())
}

fn bind_loopback_listeners(port: u16) -> Result<Vec<TcpListener>, OAuthError> {
    let mut listeners = Vec::new();
    let mut errors = Vec::new();

    match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => {
            l.set_nonblocking(false).ok();
            listeners.push(l);
        }
        Err(e) => errors.push(format!("127.0.0.1:{port}: {e}")),
    }
    // IPv6 localhost — browsers often resolve "localhost" here
    match TcpListener::bind(("::1", port)) {
        Ok(l) => {
            l.set_nonblocking(false).ok();
            listeners.push(l);
        }
        Err(e) => errors.push(format!("[::1]:{port}: {e}")),
    }

    if listeners.is_empty() {
        return Err(OAuthError::Message(format!(
            "Não foi possível abrir a porta {port} ({}). Feche outro Calendar Goat e tente de novo.",
            errors.join("; ")
        )));
    }
    Ok(listeners)
}

/// Login loopback (Google ou Microsoft) — mesmo fluxo: browser → volta pro app.
pub fn run_google_loopback_login<F>(
    config: &OAuthConfig,
    open_browser: F,
) -> Result<TokenSet, OAuthError>
where
    F: FnOnce(&str),
{
    run_provider_loopback(Provider::Google, config, open_browser)
}

/// Microsoft loopback — igual ao Google (sem digitar código).
pub fn run_microsoft_loopback_login<F>(
    config: &OAuthConfig,
    open_browser: F,
) -> Result<TokenSet, OAuthError>
where
    F: FnOnce(&str),
{
    run_provider_loopback(Provider::Microsoft, config, open_browser)
}

fn run_provider_loopback<F>(
    provider: Provider,
    config: &OAuthConfig,
    open_browser: F,
) -> Result<TokenSet, OAuthError>
where
    F: FnOnce(&str),
{
    let (verifier, challenge) = pkce_pair();
    let state = random_state();
    let redirect_uri = OAUTH_REDIRECT_URI.to_string();

    let auth_url = match provider {
        Provider::Google => {
            let client_id = config.google_client_id.as_deref().ok_or_else(|| {
                OAuthError::Message("GOOGLE_CLIENT_ID não configurado".into())
            })?;
            build_google_auth_url(client_id, &redirect_uri, &challenge, &state)
        }
        Provider::Microsoft => {
            let client_id = config.microsoft_client_id.as_deref().ok_or_else(|| {
                OAuthError::Message("MICROSOFT_CLIENT_ID não configurado".into())
            })?;
            build_microsoft_auth_url(
                client_id,
                config.microsoft_tenant_id.as_deref(),
                &redirect_uri,
                &challenge,
                &state,
            )
        }
        Provider::Ics => {
            return Err(OAuthError::Message("ICS não usa login OAuth".into()));
        }
    };

    let label = match provider {
        Provider::Google => "Google",
        Provider::Microsoft => "Microsoft",
        Provider::Ics => "ICS",
    };

    let listeners = bind_loopback_listeners(OAUTH_CALLBACK_PORT)?;
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    let expected_state = state.clone();

    for listener in listeners {
        let tx = tx.clone();
        let expected_state = expected_state.clone();
        thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let _ = tx.send(handle_callback_stream(stream, &expected_state));
            }
        });
    }
    drop(tx);

    thread::sleep(Duration::from_millis(80));
    open_browser(&auth_url);

    let code = rx
        .recv_timeout(Duration::from_secs(180))
        .map_err(|_| {
            OAuthError::Message(format!("timeout aguardando login {label} (3 min)"))
        })?
        .map_err(OAuthError::Message)?;

    exchange_code(&provider, config, &code, &redirect_uri, &verifier)
}
