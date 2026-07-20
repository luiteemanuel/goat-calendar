use crate::auth::{
    delete_tokens, oauth::run_google_loopback_login, oauth::run_microsoft_loopback_login,
    save_tokens, OAuthConfig,
};
use crate::config_store;
use crate::conflicts::detect_conflicts;
use crate::models::{
    Account, AppConfig, Calendar, CalendarEvent, ConflictPair, Provider, SyncResult, TokenSet,
};
use crate::state::AppState;
use crate::sync::{
    microsoft::{fetch_google_profile, fetch_microsoft_profile},
    sync_all,
};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

const DEFAULT_COLORS: [&str; 6] = [
    "#1F6FEB", "#0F9D58", "#D97706", "#DB2777", "#0891B2", "#7C3AED",
];

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    // Sempre relê o disco — evita Client ID/secret antigo na memória.
    let cfg = config_store::load_config();
    *state.config.lock() = cfg.clone();
    cfg
}

#[tauri::command]
pub fn save_config(
    state: State<'_, AppState>,
    google_client_id: Option<String>,
    google_client_secret: Option<String>,
    microsoft_client_id: Option<String>,
    microsoft_tenant_id: Option<String>,
) -> Result<AppConfig, String> {
    let google = google_client_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let google_secret = google_client_secret
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let microsoft = microsoft_client_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let tenant = microsoft_tenant_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let cfg = AppConfig {
        use_mock_data: google.is_none() && microsoft.is_none(),
        google_client_id: google,
        google_client_secret: google_secret,
        microsoft_client_id: microsoft,
        microsoft_tenant_id: tenant,
    };
    config_store::save_config(&cfg)?;
    *state.config.lock() = cfg.clone();
    Ok(cfg)
}

#[tauri::command]
pub fn open_external(url: String) -> Result<(), String> {
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> Result<Vec<Account>, String> {
    state.db.lock().list_accounts().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_calendars(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<Calendar>, String> {
    state
        .db
        .lock()
        .list_calendars(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_events(
    state: State<'_, AppState>,
    start: String,
    end: String,
) -> Result<(Vec<CalendarEvent>, Vec<ConflictPair>), String> {
    let events = state
        .db
        .lock()
        .list_events_in_range(&start, &end)
        .map_err(|e| e.to_string())?;
    Ok(detect_conflicts(&events))
}

#[tauri::command]
pub fn set_account_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    state
        .db
        .lock()
        .set_account_enabled(&id, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_account_color(
    state: State<'_, AppState>,
    id: String,
    color: String,
) -> Result<(), String> {
    state
        .db
        .lock()
        .update_account_color(&id, &color)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_calendar_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    state
        .db
        .lock()
        .set_calendar_enabled(&id, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_account(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = delete_tokens(&id);
    state
        .db
        .lock()
        .delete_account(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_now(state: State<'_, AppState>) -> Result<SyncResult, String> {
    let config = state.config.lock().clone();
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || sync_all(db, &config))
        .await
        .map_err(|e| format!("task sync: {e}"))?
}

fn prepare_real_mode(state: &AppState, config: &mut AppConfig) -> Result<(), String> {
    if config.use_mock_data {
        config.use_mock_data = false;
        config_store::save_config(config)?;
        *state.config.lock() = config.clone();
        let demo_ids = ["acc-ms-work", "acc-google-work", "acc-ms-personal"];
        let db = state.db.lock();
        for id in demo_ids {
            let _ = db.delete_account(id);
        }
    }
    Ok(())
}

fn finalize_account(
    app: &AppHandle,
    state: &AppState,
    provider: Provider,
    tokens: &TokenSet,
    config: &AppConfig,
) -> Result<Account, String> {
    let (email, display_name) = match provider {
        Provider::Google => fetch_google_profile(&tokens.access_token)?,
        Provider::Microsoft => fetch_microsoft_profile(&tokens.access_token)?,
        Provider::Ics => {
            return Err("ICS não usa OAuth".into());
        }
    };

    let existing = {
        let db = state.db.lock();
        db.list_accounts()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|a| a.email.eq_ignore_ascii_case(&email) && a.provider == provider)
    };

    let account = if let Some(mut acc) = existing {
        acc.display_name = display_name;
        acc.needs_reauth = false;
        acc.enabled = true;
        acc
    } else {
        let color_index = {
            let db = state.db.lock();
            db.list_accounts().map(|a| a.len()).unwrap_or(0) % DEFAULT_COLORS.len()
        };
        Account {
            id: Uuid::new_v4().to_string(),
            provider,
            email,
            display_name,
            color: DEFAULT_COLORS[color_index].into(),
            enabled: true,
            needs_reauth: false,
        }
    };

    // Persist account first so UI can show it even if token store hiccups.
    state
        .db
        .lock()
        .upsert_account(&account)
        .map_err(|e| e.to_string())?;

    save_tokens(&account.id, tokens).map_err(|e| e.to_string())?;

    let mut sync_cfg = config.clone();
    sync_cfg.use_mock_data = false;
    let sync_result = sync_all(state.db.clone(), &sync_cfg);
    let _ = app.emit("account-connected", &account);
    if let Err(e) = sync_result {
        let _ = app.emit("sync-error", e);
    }
    Ok(account)
}

#[tauri::command]
pub fn import_google_oauth_json(
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<AppConfig, String> {
    let mut cfg = config_store::load_config();
    let (client_id, client_secret) = config_store::load_google_oauth_json(path.as_deref())?;
    cfg.google_client_id = Some(client_id);
    cfg.google_client_secret = client_secret;
    cfg.use_mock_data = false;
    config_store::save_config(&cfg)?;
    *state.config.lock() = cfg.clone();
    Ok(cfg)
}

#[tauri::command]
pub async fn connect_account(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: String,
) -> Result<Account, String> {
    let provider = Provider::parse(&provider).ok_or_else(|| "provider inválido".to_string())?;
    let mut config = config_store::load_config();
    *state.config.lock() = config.clone();

    let missing = match provider {
        Provider::Google if config.google_client_id.is_none() => {
            Some("Falta o Google Client ID. Abra Contas e cole o ID (uma vez).")
        }
        Provider::Microsoft if config.microsoft_client_id.is_none() => {
            Some("Falta o Microsoft Client ID. Abra Contas e cole o ID (uma vez).")
        }
        _ => None,
    };
    if let Some(msg) = missing {
        return Err(msg.into());
    }

    prepare_real_mode(&state, &mut config)?;

    let oauth_cfg = OAuthConfig {
        google_client_id: config.google_client_id.clone(),
        google_client_secret: config.google_client_secret.clone(),
        microsoft_client_id: config.microsoft_client_id.clone(),
        microsoft_tenant_id: config.microsoft_tenant_id.clone(),
    };

    let provider_for_login = provider.clone();
    let tokens = tauri::async_runtime::spawn_blocking(move || {
        let open = |url: &str| {
            let _ = tauri_plugin_opener::open_url(url, None::<&str>);
        };
        match provider_for_login {
            Provider::Google => run_google_loopback_login(&oauth_cfg, open),
            Provider::Microsoft => run_microsoft_loopback_login(&oauth_cfg, open),
            Provider::Ics => Err(crate::auth::oauth::OAuthError::Message(
                "ICS: use add_ics_feed".into(),
            )),
        }
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("task oauth: {e}"))??;

    finalize_account(&app, &state, provider, &tokens, &config)
}

/// Adiciona calendário por URL ICS / webcal (sem OAuth / sem admin).
#[tauri::command]
pub async fn add_ics_feed(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    name: Option<String>,
) -> Result<Account, String> {
    let url = crate::sync::normalize_ics_url(&url)?;
    let display = name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Outlook ICS".into());

    // Valida o feed antes de salvar.
    let url_check = url.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(45))
            .user_agent("CalendarGoat/0.3 (ICS)")
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client.get(&url_check).send().map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!(
                "Não deu pra baixar o ICS (HTTP {}). Confira se o link é o .ics (não .html) e se está público.",
                resp.status()
            ));
        }
        let body = resp.text().map_err(|e| e.to_string())?;
        if !body.to_ascii_uppercase().contains("BEGIN:VCALENDAR") {
            return Err("Resposta não parece um calendário ICS".into());
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("task ics: {e}"))??;

    let mut config = config_store::load_config();
    prepare_real_mode(&state, &mut config)?;

    let color_idx = {
        let db = state.db.lock();
        db.list_accounts()
            .map(|a| a.len())
            .unwrap_or(0)
            % DEFAULT_COLORS.len()
    };

    let account = Account {
        id: Uuid::new_v4().to_string(),
        provider: Provider::Ics,
        email: url,
        display_name: Some(display),
        color: DEFAULT_COLORS[color_idx].to_string(),
        enabled: true,
        needs_reauth: false,
    };

    state
        .db
        .lock()
        .upsert_account(&account)
        .map_err(|e| e.to_string())?;

    let sync_cfg = {
        let mut c = config.clone();
        c.use_mock_data = false;
        c
    };
    let sync_result = sync_all(state.db.clone(), &sync_cfg);
    let _ = app.emit("account-connected", &account);
    if let Err(e) = sync_result {
        let _ = app.emit("sync-error", e);
    }
    Ok(account)
}

#[tauri::command]
pub fn oauth_redirect_hint() -> String {
    crate::auth::OAUTH_REDIRECT_URI.to_string()
}

#[tauri::command]
pub fn request_notification_permission(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_notification::NotificationExt;
    let perm = app.notification().permission_state().map_err(|e| e.to_string())?;
    if perm != tauri_plugin_notification::PermissionState::Granted {
        app.notification()
            .request_permission()
            .map_err(|e| e.to_string())?;
    }
    Ok(true)
}

#[tauri::command]
pub fn tick_notifications(app: AppHandle, state: State<'_, AppState>) -> Result<usize, String> {
    let db = state.db.lock();
    state.notifier.tick(&app, &db)
}

#[tauri::command]
pub fn seed_demo(state: State<'_, AppState>) -> Result<(), String> {
    let mut cfg = state.config.lock();
    cfg.use_mock_data = true;
    drop(cfg);
    let config = state.config.lock().clone();
    sync_all(state.db.clone(), &config).map(|_| ())
}
