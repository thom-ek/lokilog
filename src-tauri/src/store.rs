//! Local SQLite storage for connection profiles, saved queries and query history.
//! Secrets (passwords, tokens) are not stored here — see `secrets.rs`.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};

const HISTORY_LIMIT: i64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionKind {
    Direct,
    Grafana,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthKind {
    None,
    Basic,
    Bearer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: Option<i64>,
    pub name: String,
    pub kind: ConnectionKind,
    pub url: String,
    pub datasource_uid: Option<String>,
    pub auth: AuthKind,
    pub username: Option<String>,
    pub tenant_id: Option<String>,
    pub tls_insecure: bool,
    /// Extra trusted CA certificates (PEM), on top of the system roots.
    pub ca_cert: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedQuery {
    pub id: Option<i64>,
    pub name: String,
    pub query: String,
    /// Query builder model (frontend-defined JSON), if the query was built visually.
    pub builder: Option<Value>,
    /// Time range (frontend-defined JSON): relative preset or absolute range.
    pub time_range: Value,
    pub profile_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistoryItem {
    pub query: String,
    pub profile_id: Option<i64>,
    pub executed_at: i64,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
            -- Deleted rows (history, queries) are overwritten in the file instead of lingering in free pages.
            PRAGMA secure_delete = ON;
            CREATE TABLE IF NOT EXISTS profiles (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                url TEXT NOT NULL,
                datasource_uid TEXT,
                auth TEXT NOT NULL,
                username TEXT,
                tenant_id TEXT,
                tls_insecure INTEGER NOT NULL DEFAULT 0,
                ca_cert TEXT
            );
            CREATE TABLE IF NOT EXISTS saved_queries (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                query TEXT NOT NULL,
                builder TEXT,
                time_range TEXT NOT NULL,
                profile_id INTEGER REFERENCES profiles(id) ON DELETE SET NULL,
                created_at INTEGER NOT NULL DEFAULT (unixepoch())
            );
            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY,
                query TEXT NOT NULL,
                profile_id INTEGER REFERENCES profiles(id) ON DELETE CASCADE,
                executed_at INTEGER NOT NULL DEFAULT (unixepoch())
            );",
        )?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    pub fn profiles(&self) -> Result<Vec<Profile>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, kind, url, datasource_uid, auth, username, tenant_id, tls_insecure, ca_cert
             FROM profiles ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], profile_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn profile(&self, id: i64) -> Result<Profile> {
        self.conn
            .query_row(
                "SELECT id, name, kind, url, datasource_uid, auth, username, tenant_id, tls_insecure, ca_cert
                 FROM profiles WHERE id = ?1",
                [id],
                profile_from_row,
            )
            .optional()?
            .ok_or(Error::ProfileNotFound(id))
    }

    pub fn save_profile(&self, p: &Profile) -> Result<i64> {
        let kind = enum_str(&p.kind);
        let auth = enum_str(&p.auth);
        match p.id {
            Some(id) => {
                self.conn.execute(
                    "UPDATE profiles SET name=?2, kind=?3, url=?4, datasource_uid=?5, auth=?6, username=?7,
                     tenant_id=?8, tls_insecure=?9, ca_cert=?10 WHERE id=?1",
                    params![id, p.name, kind, p.url, p.datasource_uid, auth, p.username, p.tenant_id, p.tls_insecure, p.ca_cert],
                )?;
                Ok(id)
            }
            None => {
                self.conn.execute(
                    "INSERT INTO profiles (name, kind, url, datasource_uid, auth, username, tenant_id, tls_insecure, ca_cert)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![p.name, kind, p.url, p.datasource_uid, auth, p.username, p.tenant_id, p.tls_insecure, p.ca_cert],
                )?;
                Ok(self.conn.last_insert_rowid())
            }
        }
    }

    pub fn delete_profile(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM profiles WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn saved_queries(&self) -> Result<Vec<SavedQuery>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, query, builder, time_range, profile_id FROM saved_queries ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            let builder: Option<String> = r.get(3)?;
            let time_range: String = r.get(4)?;
            Ok(SavedQuery {
                id: r.get(0)?,
                name: r.get(1)?,
                query: r.get(2)?,
                builder: builder.and_then(|b| serde_json::from_str(&b).ok()),
                time_range: serde_json::from_str(&time_range).unwrap_or(Value::Null),
                profile_id: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_query(&self, q: &SavedQuery) -> Result<i64> {
        let builder = q.builder.as_ref().map(Value::to_string);
        let time_range = q.time_range.to_string();
        match q.id {
            Some(id) => {
                self.conn.execute(
                    "UPDATE saved_queries SET name=?2, query=?3, builder=?4, time_range=?5, profile_id=?6 WHERE id=?1",
                    params![id, q.name, q.query, builder, time_range, q.profile_id],
                )?;
                Ok(id)
            }
            None => {
                self.conn.execute(
                    "INSERT INTO saved_queries (name, query, builder, time_range, profile_id) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![q.name, q.query, builder, time_range, q.profile_id],
                )?;
                Ok(self.conn.last_insert_rowid())
            }
        }
    }

    pub fn delete_query(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM saved_queries WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Records a query run, moving repeated queries to the top and capping the history length.
    pub fn add_history(&self, query: &str, profile_id: Option<i64>) -> Result<()> {
        self.conn.execute("DELETE FROM history WHERE query = ?1 AND profile_id IS ?2", params![query, profile_id])?;
        self.conn.execute("INSERT INTO history (query, profile_id) VALUES (?1, ?2)", params![query, profile_id])?;
        self.conn.execute(
            "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
            [HISTORY_LIMIT],
        )?;
        Ok(())
    }

    pub fn history(&self) -> Result<Vec<HistoryItem>> {
        let mut stmt = self.conn.prepare("SELECT query, profile_id, executed_at FROM history ORDER BY id DESC")?;
        let rows = stmt.query_map([], |r| Ok(HistoryItem { query: r.get(0)?, profile_id: r.get(1)?, executed_at: r.get(2)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn.execute("DELETE FROM history", [])?;
        // Rebuilds the file so nothing of the history is left, e.g. in the freelist.
        self.conn.execute_batch("VACUUM")?;
        Ok(())
    }
}

/// Upgrades databases created by older versions.
fn migrate(conn: &Connection) -> Result<()> {
    let has_column = |name: &str| -> rusqlite::Result<bool> {
        conn.query_row("SELECT COUNT(*) FROM pragma_table_info('profiles') WHERE name = ?1", [name], |r| r.get::<_, i64>(0))
            .map(|n| n > 0)
    };
    // Added in 0.1.2.
    if !has_column("ca_cert")? {
        conn.execute_batch("ALTER TABLE profiles ADD COLUMN ca_cert TEXT")?;
    }
    Ok(())
}

fn profile_from_row(r: &Row) -> rusqlite::Result<Profile> {
    let kind: String = r.get(2)?;
    let auth: String = r.get(5)?;
    Ok(Profile {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: str_enum(&kind).unwrap_or(ConnectionKind::Direct),
        url: r.get(3)?,
        datasource_uid: r.get(4)?,
        auth: str_enum(&auth).unwrap_or(AuthKind::None),
        username: r.get(6)?,
        tenant_id: r.get(7)?,
        tls_insecure: r.get(8)?,
        ca_cert: r.get(9)?,
    })
}

/// Serializes a unit enum to its serde name (e.g. `ConnectionKind::Grafana` → "grafana").
fn enum_str<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

fn str_enum<T: for<'de> Deserialize<'de>>(s: &str) -> Option<T> {
    serde_json::from_value(Value::String(s.to_string())).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_profile() -> Profile {
        Profile {
            id: None,
            name: "prod".into(),
            kind: ConnectionKind::Grafana,
            url: "https://grafana.example".into(),
            datasource_uid: Some("loki-uid".into()),
            auth: AuthKind::Bearer,
            username: None,
            tenant_id: None,
            tls_insecure: false,
            ca_cert: None,
        }
    }

    #[test]
    fn profile_roundtrip() {
        let store = Store::in_memory().unwrap();
        let id = store.save_profile(&sample_profile()).unwrap();
        let p = store.profile(id).unwrap();
        assert_eq!(p.kind, ConnectionKind::Grafana);
        assert_eq!(p.auth, AuthKind::Bearer);
        assert_eq!(p.datasource_uid.as_deref(), Some("loki-uid"));
    }

    #[test]
    fn saved_query_survives_profile_deletion() {
        let store = Store::in_memory().unwrap();
        let pid = store.save_profile(&sample_profile()).unwrap();
        store
            .save_query(&SavedQuery {
                id: None,
                name: "errors".into(),
                query: "{app=\"api\"} |= \"error\"".into(),
                builder: None,
                time_range: serde_json::json!({"type": "relative", "value": "1h"}),
                profile_id: Some(pid),
            })
            .unwrap();
        store.delete_profile(pid).unwrap();
        let qs = store.saved_queries().unwrap();
        assert_eq!(qs.len(), 1);
        assert_eq!(qs[0].profile_id, None);
        assert_eq!(qs[0].time_range["value"], "1h");
    }

    #[test]
    fn history_dedupes() {
        let store = Store::in_memory().unwrap();
        store.add_history("a", None).unwrap();
        store.add_history("b", None).unwrap();
        store.add_history("a", None).unwrap();
        let h: Vec<_> = store.history().unwrap().into_iter().map(|h| h.query).collect();
        assert_eq!(h, ["a", "b"]);
    }

    #[test]
    fn clear_history_removes_all() {
        let store = Store::in_memory().unwrap();
        store.add_history("a", None).unwrap();
        store.add_history("b", None).unwrap();
        store.clear_history().unwrap();
        assert!(store.history().unwrap().is_empty());
    }

    #[test]
    fn migrates_profiles_without_ca_cert() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE profiles (
                id INTEGER PRIMARY KEY, name TEXT NOT NULL, kind TEXT NOT NULL, url TEXT NOT NULL,
                datasource_uid TEXT, auth TEXT NOT NULL, username TEXT, tenant_id TEXT,
                tls_insecure INTEGER NOT NULL DEFAULT 0
            );
            INSERT INTO profiles (name, kind, url, auth, tls_insecure) VALUES ('old', 'direct', 'https://loki', 'none', 1);",
        )
        .unwrap();
        let store = Store::init(conn).unwrap();
        let p = &store.profiles().unwrap()[0];
        assert_eq!(p.name, "old");
        assert!(p.tls_insecure);
        assert_eq!(p.ca_cert, None);
        let mut p = p.clone();
        p.ca_cert = Some("PEM".into());
        store.save_profile(&p).unwrap();
        assert_eq!(store.profile(p.id.unwrap()).unwrap().ca_cert.as_deref(), Some("PEM"));
    }
}
