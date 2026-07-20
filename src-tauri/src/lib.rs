mod auth;
mod commands;
mod config_store;
mod conflicts;
mod db;
mod models;
mod notifications;
mod state;
mod sync;

use notifications::{spawn_notification_loop, NotificationScheduler};
use parking_lot::Mutex;
use state::{db_path, load_config, AppState};
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Load .env from project root if present (dev)
    let _ = load_dotenv();

    let config = load_config();
    let database = db::Database::open(&db_path()).expect("failed to open database");
    let db = Arc::new(Mutex::new(database));
    let notifier = Arc::new(NotificationScheduler::new());

    // Seed mock data on first run when no OAuth clients configured
    if config.use_mock_data {
        let _ = sync::seed_mock_data(&db.lock());
    }

    let state = AppState {
        db: db.clone(),
        config: Mutex::new(config),
        notifier: notifier.clone(),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_shell::init())
        .manage(state)
        .setup(move |app| {
            spawn_notification_loop(app.handle().clone(), db.clone(), notifier.clone());

            // Background sync every 10 minutes
            let handle_db = db.clone();
            let handle_app = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(600));
                if let Some(state) = handle_app.try_state::<AppState>() {
                    let config = state.config.lock().clone();
                    let _ = sync::sync_all(handle_db.clone(), &config);
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::import_google_oauth_json,
            commands::open_external,
            commands::list_accounts,
            commands::list_calendars,
            commands::list_events,
            commands::set_account_enabled,
            commands::set_account_color,
            commands::set_calendar_enabled,
            commands::remove_account,
            commands::sync_now,
            commands::connect_account,
            commands::add_ics_feed,
            commands::oauth_redirect_hint,
            commands::request_notification_permission,
            commands::tick_notifications,
            commands::seed_demo,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Calendar Goat");
}

fn load_dotenv() {
    let candidates = [
        std::path::PathBuf::from(".env"),
        std::path::PathBuf::from("../.env"),
    ];
    for path in candidates {
        if let Ok(contents) = std::fs::read_to_string(&path) {
            for line in contents.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = line.split_once('=') {
                    let k = k.trim();
                    let v = v.trim().trim_matches('"');
                    if std::env::var(k).is_err() {
                        std::env::set_var(k, v);
                    }
                }
            }
            break;
        }
    }
}
