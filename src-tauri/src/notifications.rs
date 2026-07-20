use crate::db::Database;
use chrono::{DateTime, Duration, Utc};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::sync::Arc;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

pub struct NotificationScheduler {
    fired: Mutex<HashSet<String>>,
}

impl NotificationScheduler {
    pub fn new() -> Self {
        Self {
            fired: Mutex::new(HashSet::new()),
        }
    }

    pub fn tick(&self, app: &AppHandle, db: &Database) -> Result<usize, String> {
        let now = Utc::now();
        let horizon = (now + Duration::hours(24)).to_rfc3339();
        let events = db
            .list_upcoming_events(&now.to_rfc3339(), 50)
            .map_err(|e| e.to_string())?;

        let mut sent = 0usize;
        let mut fired = self.fired.lock();

        for event in events {
            if event.start > horizon {
                break;
            }
            let start = DateTime::parse_from_rfc3339(&event.start)
                .map_err(|e| e.to_string())?
                .with_timezone(&Utc);
            let minutes = event.reminder_minutes.unwrap_or(10);
            let remind_at = start - Duration::minutes(minutes as i64);
            let key = format!("{}:{}", event.id, minutes);

            if now >= remind_at && now < start && !fired.contains(&key) {
                let when = start.format("%H:%M");
                let body = if let Some(loc) = &event.location {
                    format!("Às {when} · {loc}")
                } else {
                    format!("Às {when}")
                };
                app.notification()
                    .builder()
                    .title(&event.title)
                    .body(&body)
                    .show()
                    .map_err(|e| e.to_string())?;
                fired.insert(key);
                sent += 1;
            }
        }

        // prune old keys occasionally
        if fired.len() > 500 {
            fired.clear();
        }

        Ok(sent)
    }
}

pub fn spawn_notification_loop(
    app: AppHandle,
    db: Arc<Mutex<Database>>,
    scheduler: Arc<NotificationScheduler>,
) {
    std::thread::spawn(move || loop {
        {
            let db = db.lock();
            let _ = scheduler.tick(&app, &db);
        }
        std::thread::sleep(std::time::Duration::from_secs(30));
    });
}
