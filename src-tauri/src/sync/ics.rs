//! Sync de calendário via feed ICS / webcal (ex.: Outlook “Publicar calendário”).

use crate::db::Database;
use crate::models::{Account, Calendar, CalendarEvent};
use chrono::{DateTime, Duration, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Utc};
use uuid::Uuid;

pub fn sync_ics_account(
    db: &Database,
    account: &Account,
    window_start: &str,
    window_end: &str,
) -> Result<usize, String> {
    let url = normalize_ics_url(&account.email)?;
    let body = fetch_ics(&url)?;
    let events = parse_vevents(&body)?;

    let window_start_dt = DateTime::parse_from_rfc3339(window_start)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| e.to_string())?;
    let window_end_dt = DateTime::parse_from_rfc3339(window_end)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| e.to_string())?;

    let cal_remote = &url;
    let calendar = if let Some(existing) = db
        .find_calendar_by_remote(&account.id, cal_remote)
        .map_err(|e| e.to_string())?
    {
        existing
    } else {
        let cal = Calendar {
            id: Uuid::new_v4().to_string(),
            account_id: account.id.clone(),
            remote_id: cal_remote.clone(),
            name: account
                .display_name
                .clone()
                .unwrap_or_else(|| "Calendário ICS".into()),
            color: Some(account.color.clone()),
            enabled: true,
            is_primary: true,
        };
        db.upsert_calendar(&cal).map_err(|e| e.to_string())?;
        cal
    };

    let mut keep_remote = Vec::new();
    let mut upserted = 0usize;

    for raw in events {
        if raw.status.as_deref() == Some("CANCELLED") {
            continue;
        }
        let Some((start, end, all_day)) = raw.to_bounds() else {
            continue;
        };
        // Inclui se intersecta a janela
        if end < window_start_dt || start > window_end_dt {
            continue;
        }

        let remote_id = raw
            .uid
            .clone()
            .unwrap_or_else(|| format!("{}-{}", start.timestamp(), raw.summary.as_deref().unwrap_or("evt")));
        keep_remote.push(remote_id.clone());

        let existing_id = db
            .find_event_id_by_remote(&calendar.id, &remote_id)
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        let event = CalendarEvent {
            id: existing_id,
            account_id: account.id.clone(),
            calendar_id: calendar.id.clone(),
            remote_id,
            title: raw
                .summary
                .unwrap_or_else(|| "(sem título)".into()),
            start: start.to_rfc3339(),
            end: end.to_rfc3339(),
            all_day,
            location: raw.location,
            description: raw.description,
            color: account.color.clone(),
            reminder_minutes: None,
            updated_at: Some(Utc::now().to_rfc3339()),
            has_conflict: false,
        };
        db.upsert_event(&event).map_err(|e| e.to_string())?;
        upserted += 1;
    }

    let _ = db.delete_events_not_in(&calendar.id, &keep_remote);
    Ok(upserted)
}

pub fn normalize_ics_url(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("URL ICS vazia".into());
    }
    let url = if let Some(rest) = t.strip_prefix("webcal://") {
        format!("https://{rest}")
    } else if let Some(rest) = t.strip_prefix("WEBCAL://") {
        format!("https://{rest}")
    } else if t.starts_with("http://") || t.starts_with("https://") {
        t.to_string()
    } else {
        return Err("URL ICS deve começar com https:// ou webcal://".into());
    };
    Ok(url)
}

fn fetch_ics(url: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .connect_timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::limited(10))
        .user_agent("CalendarGoat/0.3 (ICS sync)")
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(url).send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!(
            "ICS HTTP {}: {}",
            resp.status(),
            resp.text().unwrap_or_default().chars().take(200).collect::<String>()
        ));
    }
    resp.text().map_err(|e| e.to_string())
}

#[derive(Debug, Default)]
struct RawEvent {
    uid: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    status: Option<String>,
    dtstart: Option<String>,
    dtend: Option<String>,
    duration: Option<String>,
}

impl RawEvent {
    fn to_bounds(&self) -> Option<(DateTime<Utc>, DateTime<Utc>, bool)> {
        let start_raw = self.dtstart.as_deref()?;
        let (start, all_day) = parse_ics_datetime(start_raw)?;
        let end = if let Some(end_raw) = self.dtend.as_deref() {
            parse_ics_datetime(end_raw)?.0
        } else if let Some(dur) = self.duration.as_deref() {
            start + parse_ics_duration(dur)?
        } else if all_day {
            start + Duration::days(1)
        } else {
            start + Duration::hours(1)
        };
        Some((start, end, all_day))
    }
}

fn parse_vevents(body: &str) -> Result<Vec<RawEvent>, String> {
    let unfolded = unfold_ics(body);
    let mut out = Vec::new();
    let mut current: Option<RawEvent> = None;

    for line in unfolded.lines() {
        let line = line.trim_end_matches('\r');
        if line.eq_ignore_ascii_case("BEGIN:VEVENT") {
            current = Some(RawEvent::default());
            continue;
        }
        if line.eq_ignore_ascii_case("END:VEVENT") {
            if let Some(ev) = current.take() {
                out.push(ev);
            }
            continue;
        }
        let Some(ev) = current.as_mut() else {
            continue;
        };
        let (name, value) = split_prop(line);
        let name_upper = name.to_ascii_uppercase();
        // name may be DTSTART;TZID=... → take before ';'
        let base = name_upper.split(';').next().unwrap_or(&name_upper);
        match base {
            "UID" => ev.uid = Some(unescape_ics(value)),
            "SUMMARY" => ev.summary = Some(unescape_ics(value)),
            "DESCRIPTION" => ev.description = Some(unescape_ics(value)),
            "LOCATION" => ev.location = Some(unescape_ics(value)),
            "STATUS" => ev.status = Some(unescape_ics(value)),
            "DTSTART" => ev.dtstart = Some(format_prop_with_params(name, value)),
            "DTEND" => ev.dtend = Some(format_prop_with_params(name, value)),
            "DURATION" => ev.duration = Some(value.to_string()),
            _ => {}
        }
    }
    Ok(out)
}

fn format_prop_with_params(name: &str, value: &str) -> String {
    // Keep params so parse_ics_datetime can see VALUE=DATE
    if name.contains(';') {
        format!("{name}:{value}")
    } else {
        value.to_string()
    }
}

fn unfold_ics(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    for line in body.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            out.push_str(line.trim_start_matches([' ', '\t']));
        } else {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(line);
        }
    }
    out
}

fn split_prop(line: &str) -> (&str, &str) {
    if let Some((n, v)) = line.split_once(':') {
        (n, v)
    } else {
        (line, "")
    }
}

fn unescape_ics(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

/// Accepts either bare value or `DTSTART;VALUE=DATE:20260101` / `DTSTART:20260101T120000Z`
fn parse_ics_datetime(raw: &str) -> Option<(DateTime<Utc>, bool)> {
    let (params, value): (String, &str) = if let Some((left, right)) = raw.split_once(':') {
        let left_u = left.to_ascii_uppercase();
        if left_u.starts_with("DTSTART") || left_u.starts_with("DTEND") {
            (left_u, right)
        } else {
            (String::new(), raw)
        }
    } else {
        (String::new(), raw)
    };

    let is_date = params.contains("VALUE=DATE") || (value.len() == 8 && !value.contains('T'));
    if is_date {
        let d = NaiveDate::parse_from_str(value, "%Y%m%d").ok()?;
        let dt = Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0)?);
        return Some((dt, true));
    }

    let value = value.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(value) {
        return Some((dt.with_timezone(&Utc), false));
    }
    // 20260120T150000Z
    if value.ends_with('Z') {
        let naive = NaiveDateTime::parse_from_str(value.trim_end_matches('Z'), "%Y%m%dT%H%M%S")
            .or_else(|_| NaiveDateTime::parse_from_str(value.trim_end_matches('Z'), "%Y%m%dT%H%M%SZ"))
            .ok()?;
        return Some((Utc.from_utc_datetime(&naive), false));
    }
    // Floating / TZID — Brasil (Sesatech) ≈ UTC-3
    let naive = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S").ok()?;
    let params_u = params.to_ascii_uppercase();
    if params_u.contains("SOUTH AMERICA")
        || params_u.contains("BRASILIA")
        || params_u.contains("SAO_PAULO")
        || params_u.contains("TZID=")
    {
        let off = FixedOffset::west_opt(3 * 3600)?;
        let local = off.from_local_datetime(&naive).single()?;
        return Some((local.with_timezone(&Utc), false));
    }
    Some((Utc.from_utc_datetime(&naive), false))
}

fn parse_ics_duration(s: &str) -> Option<Duration> {
    // Basic PT1H30M / P1D
    let s = s.trim().trim_start_matches('P');
    let mut secs = 0i64;
    if let Some(days) = s.strip_suffix('D').and_then(|d| d.parse::<i64>().ok()) {
        return Some(Duration::days(days));
    }
    let s = s.trim_start_matches('T');
    let mut rest = s;
    if let Some(i) = rest.find('H') {
        let h: i64 = rest[..i].parse().ok()?;
        secs += h * 3600;
        rest = &rest[i + 1..];
    }
    if let Some(i) = rest.find('M') {
        let m: i64 = rest[..i].parse().ok()?;
        secs += m * 60;
        rest = &rest[i + 1..];
    }
    if let Some(sec_s) = rest.strip_suffix('S') {
        let s: i64 = sec_s.parse().ok()?;
        secs += s;
    }
    Some(Duration::seconds(secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_vevent() {
        let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:1\nSUMMARY:Daily\nDTSTART:20260720T140000Z\nDTEND:20260720T150000Z\nEND:VEVENT\nEND:VCALENDAR\n";
        let evs = parse_vevents(ics).unwrap();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].summary.as_deref(), Some("Daily"));
        let (s, e, all) = evs[0].to_bounds().unwrap();
        assert!(!all);
        assert!(e > s);
    }
}
