use crate::models::AppConfig;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("calendar-goat")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

#[derive(Debug, Deserialize)]
struct GoogleClientFields {
    client_id: String,
    #[serde(default)]
    client_secret: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleOAuthJson {
    installed: Option<GoogleClientFields>,
    web: Option<GoogleClientFields>,
}

/// Lê o JSON baixado do Google Cloud (`client_secret_….json`).
/// Importa client_id + client_secret (Desktop e Web).
/// Se `path` for None, procura em Downloads e na pasta do projeto.
pub fn load_google_oauth_json(path: Option<&str>) -> Result<(String, Option<String>), String> {
    let path = match path {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p.trim()),
        _ => find_google_oauth_json().ok_or_else(|| {
            String::from(
                "JSON do Google não encontrado. Baixe o client_secret_*.json do Console e coloque em ~/Downloads ou na pasta do projeto.",
            )
        })?,
    };
    parse_google_oauth_json(&path)
}

fn find_google_oauth_json() -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = dirs::download_dir() {
        dirs.push(d);
    }
    if let Some(h) = dirs::home_dir() {
        dirs.push(h.join("Downloads"));
        dirs.push(h.join("Documents/calendar-goat"));
    }
    dirs.push(PathBuf::from("/home/luite/Documents/calendar-goat"));

    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let mut matches: Vec<PathBuf> = entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("client_secret_") && n.ends_with(".json"))
                        .unwrap_or(false)
                })
                .collect();
            matches.sort();
            if let Some(p) = matches.pop() {
                return Some(p);
            }
        }
    }
    None
}

fn parse_google_oauth_json(path: &Path) -> Result<(String, Option<String>), String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("ler {}: {e}", path.display()))?;
    let parsed: GoogleOAuthJson =
        serde_json::from_str(&raw).map_err(|e| format!("JSON Google inválido: {e}"))?;
    let fields = parsed
        .installed
        .or(parsed.web)
        .ok_or_else(|| "JSON sem bloco installed/web".to_string())?;
    let id = fields.client_id.trim().to_string();
    if id.is_empty() {
        return Err("client_id vazio no JSON".into());
    }
    // Google exige o secret do JSON também no cliente Desktop (installed).
    let secret = fields
        .client_secret
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok((id, secret))
}

pub fn load_config() -> AppConfig {
    let mut cfg = AppConfig {
        google_client_id: None,
        google_client_secret: None,
        microsoft_client_id: None,
        microsoft_tenant_id: None,
        use_mock_data: true,
    };

    if let Ok(raw) = std::fs::read_to_string(config_path()) {
        if let Ok(file_cfg) = serde_json::from_str::<AppConfig>(&raw) {
            cfg = file_cfg;
        }
    }

    // Env vars override file (dev convenience)
    if let Ok(v) = std::env::var("GOOGLE_CLIENT_ID") {
        if !v.is_empty() {
            cfg.google_client_id = Some(v);
        }
    }
    if let Ok(v) = std::env::var("GOOGLE_CLIENT_SECRET") {
        if !v.is_empty() {
            cfg.google_client_secret = Some(v);
        }
    }
    if let Ok(v) = std::env::var("MICROSOFT_CLIENT_ID") {
        if !v.is_empty() {
            cfg.microsoft_client_id = Some(v);
        }
    }
    if let Ok(v) = std::env::var("MICROSOFT_TENANT_ID") {
        if !v.is_empty() {
            cfg.microsoft_tenant_id = Some(v);
        }
    }
    if std::env::var("CALENDAR_GOAT_MOCK")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        cfg.use_mock_data = true;
    } else {
        // Real mode if any client id is present
        cfg.use_mock_data = cfg.google_client_id.is_none() && cfg.microsoft_client_id.is_none();
    }

    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let raw = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(config_path(), raw).map_err(|e| e.to_string())
}
