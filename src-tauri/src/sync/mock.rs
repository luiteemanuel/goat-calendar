use crate::db::Database;
use crate::models::{Account, Calendar, CalendarEvent, Provider};
use chrono::{Duration, Local, Timelike, Utc};
use uuid::Uuid;

const COLORS: [&str; 3] = ["#1F6FEB", "#0F9D58", "#D97706"];

pub fn seed_mock_data(db: &Database) -> Result<(), String> {
    // Clear and reseed for demo consistency
    let existing = db.list_accounts().map_err(|e| e.to_string())?;
    if existing.is_empty() {
        let accounts = [
            (
                "acc-ms-work",
                Provider::Microsoft,
                "trabalho@hotmail.com",
                "Empresa A",
                COLORS[0],
            ),
            (
                "acc-google-work",
                Provider::Google,
                "trabalho@gmail.com",
                "Empresa B",
                COLORS[1],
            ),
            (
                "acc-ms-personal",
                Provider::Microsoft,
                "pessoal@hotmail.com",
                "Pessoal",
                COLORS[2],
            ),
        ];

        for (id, provider, email, name, color) in accounts {
            db.upsert_account(&Account {
                id: id.into(),
                provider,
                email: email.into(),
                display_name: Some(name.into()),
                color: color.into(),
                enabled: true,
                needs_reauth: false,
            })
            .map_err(|e| e.to_string())?;

            let cal_id = format!("cal-{id}");
            db.upsert_calendar(&Calendar {
                id: cal_id.clone(),
                account_id: id.into(),
                remote_id: "primary".into(),
                name: "Principal".into(),
                color: Some(color.into()),
                enabled: true,
                is_primary: true,
            })
            .map_err(|e| e.to_string())?;
        }
    }

    db.clear_all_events().map_err(|e| e.to_string())?;

    let today = Local::now().date_naive();
    let base = today
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_local_timezone(Local)
        .unwrap()
        .with_timezone(&Utc);

    let samples: Vec<(&str, &str, i64, i64, &str, bool)> = vec![
        (
            "acc-ms-work",
            "Standup Empresa A",
            9 * 60,
            9 * 60 + 30,
            "Meet",
            false,
        ),
        (
            "acc-google-work",
            "Review sprint",
            9 * 60 + 15,
            10 * 60 + 15,
            "Sala 2",
            false,
        ), // conflict with standup window
        (
            "acc-ms-personal",
            "Dentista",
            12 * 60,
            13 * 60,
            "Clínica",
            false,
        ),
        (
            "acc-google-work",
            "1:1 com gestor",
            14 * 60,
            14 * 60 + 45,
            "",
            false,
        ),
        (
            "acc-ms-work",
            "Cliente — demo",
            15 * 60,
            16 * 60,
            "Zoom",
            false,
        ),
        (
            "acc-ms-personal",
            "Academia",
            18 * 60,
            19 * 60 + 30,
            "Box",
            false,
        ),
        (
            "acc-ms-work",
            "Planejamento Q3",
            24 * 60 + 10 * 60,
            24 * 60 + 12 * 60,
            "",
            false,
        ),
        (
            "acc-google-work",
            "Workshop",
            24 * 60 + 11 * 60,
            24 * 60 + 13 * 60,
            "Auditório",
            false,
        ), // conflict tomorrow
        (
            "acc-ms-personal",
            "Aniversário",
            48 * 60,
            72 * 60,
            "",
            true,
        ),
        (
            "acc-google-work",
            "Deploy janela",
            -24 * 60 + 16 * 60,
            -24 * 60 + 17 * 60,
            "",
            false,
        ),
        (
            "acc-ms-work",
            "All-hands",
            72 * 60 + 11 * 60,
            72 * 60 + 12 * 60,
            "",
            false,
        ),
        (
            "acc-ms-personal",
            "Almoço família",
            96 * 60 + 12 * 60 + 30,
            96 * 60 + 14 * 60,
            "Casa",
            false,
        ),
    ];

    for (account_id, title, start_min, end_min, location, all_day) in samples {
        let color = match account_id {
            "acc-ms-work" => COLORS[0],
            "acc-google-work" => COLORS[1],
            _ => COLORS[2],
        };
        let start = if all_day {
            (base + Duration::minutes(start_min))
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_utc()
        } else {
            base + Duration::minutes(start_min)
        };
        let end = if all_day {
            (base + Duration::minutes(end_min))
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_utc()
        } else {
            base + Duration::minutes(end_min)
        };

        let event = CalendarEvent {
            id: Uuid::new_v4().to_string(),
            account_id: account_id.into(),
            calendar_id: format!("cal-{account_id}"),
            remote_id: Uuid::new_v4().to_string(),
            title: title.into(),
            start: start.to_rfc3339(),
            end: end.to_rfc3339(),
            all_day,
            location: if location.is_empty() {
                None
            } else {
                Some(location.into())
            },
            description: None,
            color: color.into(),
            reminder_minutes: Some(10),
            updated_at: Some(Utc::now().to_rfc3339()),
            has_conflict: false,
        };
        db.upsert_event(&event).map_err(|e| e.to_string())?;
    }

    // ensure "now-ish" event for notification testing near current hour
    let now = Utc::now();
    let soon = now + Duration::minutes(12);
    let soon_end = soon + Duration::minutes(30);
    if let Some(account) = db.list_accounts().map_err(|e| e.to_string())?.first() {
        let cal_id = format!("cal-{}", account.id);
        let _ = account;
        let event = CalendarEvent {
            id: Uuid::new_v4().to_string(),
            account_id: "acc-ms-personal".into(),
            calendar_id: "cal-acc-ms-personal".into(),
            remote_id: "soon-demo".into(),
            title: "Lembrete demo (em ~12 min)".into(),
            start: soon
                .with_second(0)
                .unwrap()
                .with_nanosecond(0)
                .unwrap()
                .to_rfc3339(),
            end: soon_end.to_rfc3339(),
            all_day: false,
            location: None,
            description: Some("Evento de teste de notificação".into()),
            color: COLORS[2].into(),
            reminder_minutes: Some(10),
            updated_at: Some(Utc::now().to_rfc3339()),
            has_conflict: false,
        };
        let _ = cal_id;
        db.upsert_event(&event).map_err(|e| e.to_string())?;
    }

    Ok(())
}
