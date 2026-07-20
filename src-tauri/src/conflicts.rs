use crate::models::{CalendarEvent, ConflictPair};
use chrono::{DateTime, Utc};

pub fn detect_conflicts(events: &[CalendarEvent]) -> (Vec<CalendarEvent>, Vec<ConflictPair>) {
    let mut marked = events.to_vec();
    let mut pairs = Vec::new();
    let mut conflict_ids = std::collections::HashSet::new();

    let timed: Vec<(usize, DateTime<Utc>, DateTime<Utc>)> = marked
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.all_day)
        .filter_map(|(i, e)| {
            let start = DateTime::parse_from_rfc3339(&e.start)
                .ok()?
                .with_timezone(&Utc);
            let end = DateTime::parse_from_rfc3339(&e.end)
                .ok()?
                .with_timezone(&Utc);
            if end > start {
                Some((i, start, end))
            } else {
                None
            }
        })
        .collect();

    for i in 0..timed.len() {
        for j in (i + 1)..timed.len() {
            let (ia, sa, ea) = timed[i];
            let (ib, sb, eb) = timed[j];
            if sa < eb && sb < ea {
                conflict_ids.insert(marked[ia].id.clone());
                conflict_ids.insert(marked[ib].id.clone());
                let overlap_start = sa.max(sb);
                let overlap_end = ea.min(eb);
                pairs.push(ConflictPair {
                    event_a_id: marked[ia].id.clone(),
                    event_b_id: marked[ib].id.clone(),
                    start: overlap_start.to_rfc3339(),
                    end: overlap_end.to_rfc3339(),
                });
            }
        }
    }

    for event in &mut marked {
        event.has_conflict = conflict_ids.contains(&event.id);
    }

    (marked, pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evt(id: &str, start: &str, end: &str) -> CalendarEvent {
        CalendarEvent {
            id: id.into(),
            account_id: "a".into(),
            calendar_id: "c".into(),
            remote_id: id.into(),
            title: id.into(),
            start: start.into(),
            end: end.into(),
            all_day: false,
            location: None,
            description: None,
            color: "#000".into(),
            reminder_minutes: Some(10),
            updated_at: None,
            has_conflict: false,
        }
    }

    #[test]
    fn detects_overlap() {
        let events = vec![
            evt("1", "2026-07-19T10:00:00Z", "2026-07-19T11:00:00Z"),
            evt("2", "2026-07-19T10:30:00Z", "2026-07-19T11:30:00Z"),
            evt("3", "2026-07-19T12:00:00Z", "2026-07-19T13:00:00Z"),
        ];
        let (marked, pairs) = detect_conflicts(&events);
        assert_eq!(pairs.len(), 1);
        assert!(marked[0].has_conflict);
        assert!(marked[1].has_conflict);
        assert!(!marked[2].has_conflict);
    }
}
