use crate::db::Database;
use crate::models::{Account, Calendar, CalendarEvent};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
struct GraphList<T> {
    value: Vec<T>,
    #[serde(rename = "@odata.nextLink")]
    next_link: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphCalendar {
    id: String,
    name: Option<String>,
    is_default_calendar: Option<bool>,
    hex_color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphEvent {
    id: String,
    subject: Option<String>,
    body_preview: Option<String>,
    location: Option<GraphLocation>,
    start: GraphDateTime,
    end: GraphDateTime,
    is_all_day: Option<bool>,
    last_modified_date_time: Option<String>,
    is_cancelled: Option<bool>,
    is_reminder_on: Option<bool>,
    reminder_minutes_before_start: Option<i32>,
}

#[derive(Deserialize)]
struct GraphLocation {
    #[serde(rename = "displayName")]
    display_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphDateTime {
    date_time: String,
    time_zone: Option<String>,
}

#[derive(Deserialize)]
struct GraphUser {
    mail: Option<String>,
    user_principal_name: Option<String>,
    display_name: Option<String>,
}

pub fn fetch_microsoft_profile(access_token: &str) -> Result<(String, Option<String>), String> {
    let client = reqwest::blocking::Client::new();
    let resp = client
        .get("https://graph.microsoft.com/v1.0/me")
        .bearer_auth(access_token)
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("me: {}", resp.text().unwrap_or_default()));
    }
    let user: GraphUser = resp.json().map_err(|e| e.to_string())?;
    let email = user
        .mail
        .or(user.user_principal_name)
        .unwrap_or_else(|| "microsoft@unknown".into());
    Ok((email, user.display_name))
}

pub fn sync_microsoft_account(
    db: &Database,
    account: &Account,
    access_token: &str,
    window_start: &str,
    window_end: &str,
) -> Result<usize, String> {
    let client = reqwest::blocking::Client::new();
    let resp = client
        .get("https://graph.microsoft.com/v1.0/me/calendars")
        .bearer_auth(access_token)
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("calendars: {}", resp.text().unwrap_or_default()));
    }
    let list: GraphList<GraphCalendar> = resp.json().map_err(|e| e.to_string())?;
    let mut upserted = 0usize;

    for gcal in list.value {
        let existing = db
            .find_calendar_by_remote(&account.id, &gcal.id)
            .map_err(|e| e.to_string())?;
        let calendar = if let Some(mut c) = existing {
            c.name = gcal.name.unwrap_or_else(|| "Calendar".into());
            c.color = gcal.hex_color.or(c.color);
            c.is_primary = gcal.is_default_calendar.unwrap_or(false);
            db.upsert_calendar(&c).map_err(|e| e.to_string())?;
            c
        } else {
            let calendar = Calendar {
                id: Uuid::new_v4().to_string(),
                account_id: account.id.clone(),
                remote_id: gcal.id.clone(),
                name: gcal.name.unwrap_or_else(|| "Calendar".into()),
                color: gcal.hex_color,
                enabled: true,
                is_primary: gcal.is_default_calendar.unwrap_or(false),
            };
            db.upsert_calendar(&calendar).map_err(|e| e.to_string())?;
            calendar
        };

        if !calendar.enabled {
            continue;
        }

        upserted += sync_calendar_view(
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

fn sync_calendar_view(
    db: &Database,
    client: &reqwest::blocking::Client,
    access_token: &str,
    account: &Account,
    calendar: &Calendar,
    window_start: &str,
    window_end: &str,
) -> Result<usize, String> {
    let mut upserted = 0usize;
    let mut next = Some(format!(
        "https://graph.microsoft.com/v1.0/me/calendars/{}/calendarView?startDateTime={}&endDateTime={}&$top=100&$orderby=start/dateTime",
        urlencoding::encode(&calendar.remote_id),
        urlencoding::encode(window_start),
        urlencoding::encode(window_end)
    ));

    while let Some(url) = next {
        let resp = client
            .get(&url)
            .bearer_auth(access_token)
            .header("Prefer", r#"outlook.timezone="UTC""#)
            .send()
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("calendarView: {}", resp.text().unwrap_or_default()));
        }
        let body: GraphList<GraphEvent> = resp.json().map_err(|e| e.to_string())?;
        for ge in body.value {
            if ge.is_cancelled.unwrap_or(false) {
                db.delete_event_by_remote(&calendar.id, &ge.id)
                    .map_err(|e| e.to_string())?;
                continue;
            }
            let all_day = ge.is_all_day.unwrap_or(false);
            let start = normalize_graph_dt(&ge.start.date_time, all_day, false);
            let end = normalize_graph_dt(&ge.end.date_time, all_day, true);
            let reminder = if ge.is_reminder_on.unwrap_or(true) {
                Some(ge.reminder_minutes_before_start.unwrap_or(10))
            } else {
                None
            };
            let event = CalendarEvent {
                id: Uuid::new_v4().to_string(),
                account_id: account.id.clone(),
                calendar_id: calendar.id.clone(),
                remote_id: ge.id,
                title: ge.subject.unwrap_or_else(|| "(sem título)".into()),
                start,
                end,
                all_day,
                location: ge.location.and_then(|l| l.display_name),
                description: ge.body_preview,
                color: account.color.clone(),
                reminder_minutes: reminder,
                updated_at: ge.last_modified_date_time,
                has_conflict: false,
            };
            db.upsert_event(&event).map_err(|e| e.to_string())?;
            upserted += 1;
        }
        next = body.next_link;
    }

    db.set_sync_token(&calendar.id, None)
        .map_err(|e| e.to_string())?;
    Ok(upserted)
}

fn normalize_graph_dt(dt: &str, all_day: bool, _is_end: bool) -> String {
    // Graph returns "2026-07-19T10:00:00.0000000" without Z when Prefer UTC
    if dt.contains('T') {
        let trimmed = dt.trim_end_matches('Z');
        let base = if trimmed.contains('.') {
            trimmed.split('.').next().unwrap_or(trimmed)
        } else {
            trimmed
        };
        if all_day {
            format!("{}Z", base)
        } else {
            format!("{}Z", base)
        }
    } else {
        format!("{dt}T00:00:00Z")
    }
}

pub fn fetch_google_profile(access_token: &str) -> Result<(String, Option<String>), String> {
    #[derive(Deserialize)]
    struct UserInfo {
        email: Option<String>,
        name: Option<String>,
    }
    #[derive(Deserialize)]
    struct TokenInfo {
        email: Option<String>,
    }

    let client = reqwest::blocking::Client::new();

    // 1) userinfo
    if let Ok(resp) = client
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .bearer_auth(access_token)
        .send()
    {
        if resp.status().is_success() {
            if let Ok(user) = resp.json::<UserInfo>() {
                if let Some(email) = user.email.filter(|e| !e.is_empty()) {
                    return Ok((email, user.name));
                }
            }
        }
    }

    // 2) tokeninfo fallback (works even without profile scope sometimes)
    if let Ok(resp) = client
        .get("https://oauth2.googleapis.com/tokeninfo")
        .query(&[("access_token", access_token)])
        .send()
    {
        if resp.status().is_success() {
            if let Ok(info) = resp.json::<TokenInfo>() {
                if let Some(email) = info.email.filter(|e| !e.is_empty()) {
                    return Ok((email, None));
                }
            }
        }
    }

    // 3) last resort — still create account so sync can proceed
    Ok(("google-account".into(), None))
}
