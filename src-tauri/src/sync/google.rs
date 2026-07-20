use crate::db::Database;
use crate::models::{Account, Calendar, CalendarEvent};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
struct CalendarList {
    items: Option<Vec<GoogleCalendar>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleCalendar {
    id: String,
    summary: Option<String>,
    primary: Option<bool>,
    background_color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventList {
    items: Option<Vec<GoogleEvent>>,
    next_sync_token: Option<String>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleEvent {
    id: Option<String>,
    status: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    start: Option<EventTime>,
    end: Option<EventTime>,
    updated: Option<String>,
    reminders: Option<Reminders>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventTime {
    date_time: Option<String>,
    date: Option<String>,
}

#[derive(Deserialize)]
struct Reminders {
    overrides: Option<Vec<ReminderOverride>>,
    #[serde(rename = "useDefault")]
    use_default: Option<bool>,
}

#[derive(Deserialize)]
struct ReminderOverride {
    minutes: Option<i32>,
}

pub fn sync_google_account(
    db: &Database,
    account: &Account,
    access_token: &str,
    window_start: &str,
    window_end: &str,
) -> Result<usize, String> {
    let client = reqwest::blocking::Client::new();
    let cal_resp = client
        .get("https://www.googleapis.com/calendar/v3/users/me/calendarList")
        .bearer_auth(access_token)
        .send()
        .map_err(|e| e.to_string())?;
    if !cal_resp.status().is_success() {
        return Err(format!("calendarList: {}", cal_resp.text().unwrap_or_default()));
    }
    let list: CalendarList = cal_resp.json().map_err(|e| e.to_string())?;
    let mut upserted = 0usize;

    for gcal in list.items.unwrap_or_default() {
        let existing = db
            .find_calendar_by_remote(&account.id, &gcal.id)
            .map_err(|e| e.to_string())?;
        let calendar = if let Some(c) = existing {
            let mut updated = c;
            updated.name = gcal.summary.unwrap_or_else(|| "Calendar".into());
            updated.color = gcal.background_color.or(updated.color);
            updated.is_primary = gcal.primary.unwrap_or(false);
            db.upsert_calendar(&updated).map_err(|e| e.to_string())?;
            updated
        } else {
            let calendar = Calendar {
                id: Uuid::new_v4().to_string(),
                account_id: account.id.clone(),
                remote_id: gcal.id.clone(),
                name: gcal.summary.unwrap_or_else(|| "Calendar".into()),
                color: gcal.background_color,
                enabled: true,
                is_primary: gcal.primary.unwrap_or(false),
            };
            db.upsert_calendar(&calendar).map_err(|e| e.to_string())?;
            calendar
        };

        if !calendar.enabled {
            continue;
        }

        upserted += sync_calendar_events(
            db,
            &client,
            access_token,
            account,
            &calendar,
            window_start,
            window_end,
        )?;
    }

    Ok(upserted)
}

fn sync_calendar_events(
    db: &Database,
    client: &reqwest::blocking::Client,
    access_token: &str,
    account: &Account,
    calendar: &Calendar,
    window_start: &str,
    window_end: &str,
) -> Result<usize, String> {
    let mut upserted = 0usize;
    let sync_token = db
        .get_sync_token(&calendar.id)
        .map_err(|e| e.to_string())?;
    let mut page_token: Option<String> = None;
    let mut new_sync_token: Option<String> = None;

    loop {
        let mut url = format!(
            "https://www.googleapis.com/calendar/v3/calendars/{}/events",
            urlencoding::encode(&calendar.remote_id)
        );
        let mut params = vec![
            ("singleEvents".to_string(), "true".to_string()),
            ("maxResults".to_string(), "250".to_string()),
        ];
        if let Some(ref token) = sync_token {
            params.push(("syncToken".to_string(), token.clone()));
        } else {
            params.push(("timeMin".to_string(), window_start.to_string()));
            params.push(("timeMax".to_string(), window_end.to_string()));
            params.push(("orderBy".to_string(), "startTime".to_string()));
        }
        if let Some(ref pt) = page_token {
            params.push(("pageToken".to_string(), pt.clone()));
        }
        let query: String = params
            .iter()
            .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        url.push('?');
        url.push_str(&query);

        let resp = client
            .get(&url)
            .bearer_auth(access_token)
            .send()
            .map_err(|e| e.to_string())?;

        if resp.status().as_u16() == 410 {
            db.set_sync_token(&calendar.id, None)
                .map_err(|e| e.to_string())?;
            return sync_calendar_events(
                db,
                client,
                access_token,
                account,
                calendar,
                window_start,
                window_end,
            );
        }
        if !resp.status().is_success() {
            return Err(format!("events: {}", resp.text().unwrap_or_default()));
        }

        let body: EventList = resp.json().map_err(|e| e.to_string())?;
        for ge in body.items.unwrap_or_default() {
            let remote_id = match ge.id {
                Some(id) => id,
                None => continue,
            };
            if ge.status.as_deref() == Some("cancelled") {
                db.delete_event_by_remote(&calendar.id, &remote_id)
                    .map_err(|e| e.to_string())?;
                continue;
            }
            let (start, end, all_day) = match parse_times(&ge.start, &ge.end) {
                Some(t) => t,
                None => continue,
            };
            let reminder = ge
                .reminders
                .as_ref()
                .and_then(|r| {
                    r.overrides
                        .as_ref()
                        .and_then(|o| o.first())
                        .and_then(|x| x.minutes)
                        .or(if r.use_default.unwrap_or(true) {
                            Some(10)
                        } else {
                            None
                        })
                })
                .or(Some(10));

            let event = CalendarEvent {
                id: Uuid::new_v4().to_string(),
                account_id: account.id.clone(),
                calendar_id: calendar.id.clone(),
                remote_id,
                title: ge.summary.unwrap_or_else(|| "(sem título)".into()),
                start,
                end,
                all_day,
                location: ge.location,
                description: ge.description,
                color: account.color.clone(),
                reminder_minutes: reminder,
                updated_at: ge.updated,
                has_conflict: false,
            };
            db.upsert_event(&event).map_err(|e| e.to_string())?;
            upserted += 1;
        }

        if let Some(token) = body.next_sync_token {
            new_sync_token = Some(token);
        }
        match body.next_page_token {
            Some(pt) => page_token = Some(pt),
            None => break,
        }
    }

    if let Some(token) = new_sync_token {
        db.set_sync_token(&calendar.id, Some(&token))
            .map_err(|e| e.to_string())?;
    } else if sync_token.is_none() {
        db.set_sync_token(&calendar.id, None)
            .map_err(|e| e.to_string())?;
    }

    Ok(upserted)
}

fn parse_times(
    start: &Option<EventTime>,
    end: &Option<EventTime>,
) -> Option<(String, String, bool)> {
    let start = start.as_ref()?;
    let end = end.as_ref()?;
    if let (Some(s), Some(e)) = (&start.date_time, &end.date_time) {
        return Some((s.clone(), e.clone(), false));
    }
    if let (Some(s), Some(e)) = (&start.date, &end.date) {
        let start_ts = format!("{s}T00:00:00Z");
        let end_ts = format!("{e}T00:00:00Z");
        return Some((start_ts, end_ts, true));
    }
    None
}
