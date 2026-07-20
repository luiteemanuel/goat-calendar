use crate::config_store;
use crate::db::Database;
use crate::models::AppConfig;
use crate::notifications::NotificationScheduler;
use parking_lot::Mutex;
use std::sync::Arc;

pub struct AppState {
    pub db: Arc<Mutex<Database>>,
    pub config: Mutex<AppConfig>,
    pub notifier: Arc<NotificationScheduler>,
}

pub fn load_config() -> AppConfig {
    config_store::load_config()
}

pub fn db_path() -> std::path::PathBuf {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("calendar-goat");
    dir.join("calendar.db")
}
