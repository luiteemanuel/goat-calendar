use crate::models::{Account, Calendar, CalendarEvent, Provider};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DbError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("{0}")]
    Other(String),
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| DbError::Other(e.to_string()))?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<(), DbError> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS accounts (
                id TEXT PRIMARY KEY,
                provider TEXT NOT NULL,
                email TEXT NOT NULL,
                display_name TEXT,
                color TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                needs_reauth INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS calendars (
                id TEXT PRIMARY KEY,
                account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
                remote_id TEXT NOT NULL,
                name TEXT NOT NULL,
                color TEXT,
                enabled INTEGER NOT NULL DEFAULT 1,
                is_primary INTEGER NOT NULL DEFAULT 0,
                UNIQUE(account_id, remote_id)
            );

            CREATE TABLE IF NOT EXISTS events (
                id TEXT PRIMARY KEY,
                account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
                calendar_id TEXT NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
                remote_id TEXT NOT NULL,
                title TEXT NOT NULL,
                start_ts TEXT NOT NULL,
                end_ts TEXT NOT NULL,
                all_day INTEGER NOT NULL DEFAULT 0,
                location TEXT,
                description TEXT,
                reminder_minutes INTEGER,
                updated_at TEXT,
                UNIQUE(calendar_id, remote_id)
            );

            CREATE TABLE IF NOT EXISTS sync_state (
                calendar_id TEXT PRIMARY KEY REFERENCES calendars(id) ON DELETE CASCADE,
                sync_token TEXT,
                last_sync TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_events_range ON events(start_ts, end_ts);
            CREATE INDEX IF NOT EXISTS idx_events_account ON events(account_id);
            "#,
        )?;
        Ok(())
    }

    pub fn list_accounts(&self) -> Result<Vec<Account>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, provider, email, display_name, color, enabled, needs_reauth FROM accounts ORDER BY email",
        )?;
        let rows = stmt.query_map([], |row| {
            let provider_str: String = row.get(1)?;
            Ok(Account {
                id: row.get(0)?,
                provider: Provider::parse(&provider_str).unwrap_or(Provider::Google),
                email: row.get(2)?,
                display_name: row.get(3)?,
                color: row.get(4)?,
                enabled: row.get::<_, i32>(5)? != 0,
                needs_reauth: row.get::<_, i32>(6)? != 0,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn upsert_account(&self, account: &Account) -> Result<(), DbError> {
        self.conn.execute(
            r#"
            INSERT INTO accounts (id, provider, email, display_name, color, enabled, needs_reauth)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(id) DO UPDATE SET
                provider=excluded.provider,
                email=excluded.email,
                display_name=excluded.display_name,
                color=excluded.color,
                enabled=excluded.enabled,
                needs_reauth=excluded.needs_reauth
            "#,
            params![
                account.id,
                account.provider.as_str(),
                account.email,
                account.display_name,
                account.color,
                account.enabled as i32,
                account.needs_reauth as i32
            ],
        )?;
        Ok(())
    }

    pub fn update_account_color(&self, id: &str, color: &str) -> Result<(), DbError> {
        self.conn
            .execute("UPDATE accounts SET color = ?1 WHERE id = ?2", params![color, id])?;
        Ok(())
    }

    pub fn set_account_enabled(&self, id: &str, enabled: bool) -> Result<(), DbError> {
        self.conn.execute(
            "UPDATE accounts SET enabled = ?1 WHERE id = ?2",
            params![enabled as i32, id],
        )?;
        Ok(())
    }

    pub fn set_account_needs_reauth(&self, id: &str, needs: bool) -> Result<(), DbError> {
        self.conn.execute(
            "UPDATE accounts SET needs_reauth = ?1 WHERE id = ?2",
            params![needs as i32, id],
        )?;
        Ok(())
    }

    pub fn delete_account(&self, id: &str) -> Result<(), DbError> {
        self.conn
            .execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_account(&self, id: &str) -> Result<Option<Account>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, provider, email, display_name, color, enabled, needs_reauth FROM accounts WHERE id = ?1",
        )?;
        let account = stmt
            .query_row(params![id], |row| {
                let provider_str: String = row.get(1)?;
                Ok(Account {
                    id: row.get(0)?,
                    provider: Provider::parse(&provider_str).unwrap_or(Provider::Google),
                    email: row.get(2)?,
                    display_name: row.get(3)?,
                    color: row.get(4)?,
                    enabled: row.get::<_, i32>(5)? != 0,
                    needs_reauth: row.get::<_, i32>(6)? != 0,
                })
            })
            .optional()?;
        Ok(account)
    }

    pub fn list_calendars(&self, account_id: Option<&str>) -> Result<Vec<Calendar>, DbError> {
        let mut calendars = Vec::new();
        if let Some(aid) = account_id {
            let mut stmt = self.conn.prepare(
                "SELECT id, account_id, remote_id, name, color, enabled, is_primary FROM calendars WHERE account_id = ?1 ORDER BY name",
            )?;
            let rows = stmt.query_map(params![aid], map_calendar)?;
            for row in rows {
                calendars.push(row?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT id, account_id, remote_id, name, color, enabled, is_primary FROM calendars ORDER BY name",
            )?;
            let rows = stmt.query_map([], map_calendar)?;
            for row in rows {
                calendars.push(row?);
            }
        }
        Ok(calendars)
    }

    pub fn upsert_calendar(&self, calendar: &Calendar) -> Result<(), DbError> {
        self.conn.execute(
            r#"
            INSERT INTO calendars (id, account_id, remote_id, name, color, enabled, is_primary)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(id) DO UPDATE SET
                name=excluded.name,
                color=excluded.color,
                is_primary=excluded.is_primary
            "#,
            params![
                calendar.id,
                calendar.account_id,
                calendar.remote_id,
                calendar.name,
                calendar.color,
                calendar.enabled as i32,
                calendar.is_primary as i32
            ],
        )?;
        Ok(())
    }

    pub fn set_calendar_enabled(&self, id: &str, enabled: bool) -> Result<(), DbError> {
        self.conn.execute(
            "UPDATE calendars SET enabled = ?1 WHERE id = ?2",
            params![enabled as i32, id],
        )?;
        Ok(())
    }

    pub fn find_calendar_by_remote(
        &self,
        account_id: &str,
        remote_id: &str,
    ) -> Result<Option<Calendar>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, account_id, remote_id, name, color, enabled, is_primary FROM calendars WHERE account_id = ?1 AND remote_id = ?2",
        )?;
        let cal = stmt
            .query_row(params![account_id, remote_id], map_calendar)
            .optional()?;
        Ok(cal)
    }

    pub fn upsert_event(&self, event: &CalendarEvent) -> Result<(), DbError> {
        self.conn.execute(
            r#"
            INSERT INTO events (
                id, account_id, calendar_id, remote_id, title, start_ts, end_ts,
                all_day, location, description, reminder_minutes, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(calendar_id, remote_id) DO UPDATE SET
                id=excluded.id,
                title=excluded.title,
                start_ts=excluded.start_ts,
                end_ts=excluded.end_ts,
                all_day=excluded.all_day,
                location=excluded.location,
                description=excluded.description,
                reminder_minutes=excluded.reminder_minutes,
                updated_at=excluded.updated_at
            "#,
            params![
                event.id,
                event.account_id,
                event.calendar_id,
                event.remote_id,
                event.title,
                event.start,
                event.end,
                event.all_day as i32,
                event.location,
                event.description,
                event.reminder_minutes,
                event.updated_at
            ],
        )?;
        Ok(())
    }

    pub fn delete_event_by_remote(
        &self,
        calendar_id: &str,
        remote_id: &str,
    ) -> Result<(), DbError> {
        self.conn.execute(
            "DELETE FROM events WHERE calendar_id = ?1 AND remote_id = ?2",
            params![calendar_id, remote_id],
        )?;
        Ok(())
    }

    pub fn find_event_id_by_remote(
        &self,
        calendar_id: &str,
        remote_id: &str,
    ) -> Result<Option<String>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id FROM events WHERE calendar_id = ?1 AND remote_id = ?2",
        )?;
        let id = stmt
            .query_row(params![calendar_id, remote_id], |row| row.get(0))
            .optional()?;
        Ok(id)
    }

    pub fn delete_events_not_in(
        &self,
        calendar_id: &str,
        keep_remote_ids: &[String],
    ) -> Result<usize, DbError> {
        if keep_remote_ids.is_empty() {
            let n = self.conn.execute(
                "DELETE FROM events WHERE calendar_id = ?1",
                params![calendar_id],
            )?;
            return Ok(n);
        }
        // Delete orphans — simple loop (feeds are small).
        let mut stmt = self
            .conn
            .prepare("SELECT remote_id FROM events WHERE calendar_id = ?1")?;
        let existing: Vec<String> = stmt
            .query_map(params![calendar_id], |row| row.get(0))?
            .filter_map(|r| r.ok())
            .collect();
        let mut deleted = 0usize;
        for rid in existing {
            if !keep_remote_ids.iter().any(|k| k == &rid) {
                self.delete_event_by_remote(calendar_id, &rid)?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }

    pub fn list_events_in_range(
        &self,
        start: &str,
        end: &str,
    ) -> Result<Vec<CalendarEvent>, DbError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT e.id, e.account_id, e.calendar_id, e.remote_id, e.title, e.start_ts, e.end_ts,
                   e.all_day, e.location, e.description, e.reminder_minutes, e.updated_at,
                   a.color
            FROM events e
            JOIN accounts a ON a.id = e.account_id
            JOIN calendars c ON c.id = e.calendar_id
            WHERE a.enabled = 1 AND c.enabled = 1
              AND e.start_ts < ?2 AND e.end_ts > ?1
            ORDER BY e.start_ts
            "#,
        )?;
        let rows = stmt.query_map(params![start, end], |row| {
            Ok(CalendarEvent {
                id: row.get(0)?,
                account_id: row.get(1)?,
                calendar_id: row.get(2)?,
                remote_id: row.get(3)?,
                title: row.get(4)?,
                start: row.get(5)?,
                end: row.get(6)?,
                all_day: row.get::<_, i32>(7)? != 0,
                location: row.get(8)?,
                description: row.get(9)?,
                reminder_minutes: row.get(10)?,
                updated_at: row.get(11)?,
                color: row.get(12)?,
                has_conflict: false,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn list_upcoming_events(&self, from: &str, limit: usize) -> Result<Vec<CalendarEvent>, DbError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT e.id, e.account_id, e.calendar_id, e.remote_id, e.title, e.start_ts, e.end_ts,
                   e.all_day, e.location, e.description, e.reminder_minutes, e.updated_at,
                   a.color
            FROM events e
            JOIN accounts a ON a.id = e.account_id
            JOIN calendars c ON c.id = e.calendar_id
            WHERE a.enabled = 1 AND c.enabled = 1 AND e.all_day = 0 AND e.start_ts >= ?1
            ORDER BY e.start_ts
            LIMIT ?2
            "#,
        )?;
        let rows = stmt.query_map(params![from, limit as i64], |row| {
            Ok(CalendarEvent {
                id: row.get(0)?,
                account_id: row.get(1)?,
                calendar_id: row.get(2)?,
                remote_id: row.get(3)?,
                title: row.get(4)?,
                start: row.get(5)?,
                end: row.get(6)?,
                all_day: row.get::<_, i32>(7)? != 0,
                location: row.get(8)?,
                description: row.get(9)?,
                reminder_minutes: row.get(10)?,
                updated_at: row.get(11)?,
                color: row.get(12)?,
                has_conflict: false,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get_sync_token(&self, calendar_id: &str) -> Result<Option<String>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT sync_token FROM sync_state WHERE calendar_id = ?1")?;
        let token = stmt
            .query_row(params![calendar_id], |row| row.get::<_, Option<String>>(0))
            .optional()?
            .flatten();
        Ok(token)
    }

    pub fn set_sync_token(&self, calendar_id: &str, token: Option<&str>) -> Result<(), DbError> {
        let now = chrono::Utc::now().to_rfc3339();
        self.conn.execute(
            r#"
            INSERT INTO sync_state (calendar_id, sync_token, last_sync)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(calendar_id) DO UPDATE SET
                sync_token=excluded.sync_token,
                last_sync=excluded.last_sync
            "#,
            params![calendar_id, token, now],
        )?;
        Ok(())
    }

    pub fn clear_all_events(&self) -> Result<(), DbError> {
        self.conn.execute("DELETE FROM events", [])?;
        Ok(())
    }
}

fn map_calendar(row: &rusqlite::Row<'_>) -> rusqlite::Result<Calendar> {
    Ok(Calendar {
        id: row.get(0)?,
        account_id: row.get(1)?,
        remote_id: row.get(2)?,
        name: row.get(3)?,
        color: row.get(4)?,
        enabled: row.get::<_, i32>(5)? != 0,
        is_primary: row.get::<_, i32>(6)? != 0,
    })
}
