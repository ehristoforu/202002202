//! Persistent profile: JSON settings and session, SQLite history and
//! bookmarks. One database per profile; no duplicate state in JSON.

mod profile;

use std::fmt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub use profile::{Language, Profile, Settings, Theme};

const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS history (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    url        TEXT    NOT NULL,
    title      TEXT    NOT NULL,
    visited_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS history_by_time
    ON history (visited_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS bookmarks (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    url        TEXT    NOT NULL,
    title      TEXT    NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS bookmarks_by_url ON bookmarks (url);

PRAGMA user_version = 1;
";

#[derive(Debug)]
pub enum StorageError {
    Database(rusqlite::Error),
    Io(std::io::Error),
    UnsupportedSchema(i64),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(f, "database error: {error}"),
            Self::Io(error) => write!(f, "profile I/O error: {error}"),
            Self::UnsupportedSchema(version) => {
                write!(f, "profile schema {version} is newer than this build")
            }
        }
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            Self::Io(error) => Some(error),
            Self::UnsupportedSchema(_) => None,
        }
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub visited_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestEntry {
    pub url: String,
    pub title: String,
    pub kind: String,
}

fn matches(url: &str, title: &str, query: &str) -> bool {
    url.to_lowercase().contains(query) || title.to_lowercase().contains(query)
}

pub struct Storage {
    connection: Connection,
}

impl Storage {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        Self::initialise(connection)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let connection = Connection::open_in_memory()?;
        Self::initialise(connection)
    }

    fn initialise(connection: Connection) -> Result<Self, StorageError> {
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(StorageError::UnsupportedSchema(version));
        }
        connection.execute_batch(SCHEMA)?;
        Ok(Self { connection })
    }

    pub fn record_visit(&self, url: &str, title: &str) -> Result<(), StorageError> {
        self.record_visit_at(url, title, unix_time())
    }

    pub fn record_visit_at(
        &self,
        url: &str,
        title: &str,
        visited_at: i64,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            "INSERT INTO history (url, title, visited_at) VALUES (?1, ?2, ?3)",
            params![url, title, visited_at],
        )?;
        Ok(())
    }

    pub fn history(&self, limit: usize) -> Result<Vec<HistoryEntry>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, url, title, visited_at
             FROM history
             ORDER BY visited_at DESC, id DESC
             LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            Ok(HistoryEntry {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                visited_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn clear_history(&self) -> Result<(), StorageError> {
        self.connection.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn bookmarks(&self, limit: usize) -> Result<Vec<Bookmark>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, url, title, created_at
             FROM bookmarks
             ORDER BY created_at DESC, id DESC
             LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            Ok(Bookmark {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn add_bookmark(&self, url: &str, title: &str) -> Result<bool, StorageError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO bookmarks (url, title, created_at) VALUES (?1, ?2, ?3)",
            params![url, title, unix_time()],
        )?;
        Ok(self.connection.changes() > 0)
    }

    pub fn remove_bookmark(&self, url: &str) -> Result<bool, StorageError> {
        self.connection
            .execute("DELETE FROM bookmarks WHERE url = ?1", [url])?;
        Ok(self.connection.changes() > 0)
    }

    pub fn is_bookmarked(&self, url: &str) -> Result<bool, StorageError> {
        let found: Option<i64> = self
            .connection
            .query_row("SELECT 1 FROM bookmarks WHERE url = ?1", [url], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(found.is_some())
    }

    /// Ranked history and bookmark matches for the address bar. Small limits;
    /// scan is bounded to a few hundred recent rows.
    pub fn suggestions(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SuggestEntry>, StorageError> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Ok(Vec::new());
        }

        let mut seen = std::collections::HashSet::new();
        let mut entries = Vec::new();
        for bookmark in self.bookmarks(300)? {
            if matches(&bookmark.url, &bookmark.title, &query) && seen.insert(bookmark.url.clone())
            {
                entries.push(SuggestEntry {
                    url: bookmark.url,
                    title: bookmark.title,
                    kind: "bookmark".to_owned(),
                });
            }
        }
        for visit in self.history(500)? {
            if entries.len() >= limit {
                break;
            }
            if matches(&visit.url, &visit.title, &query) && seen.insert(visit.url.clone()) {
                entries.push(SuggestEntry {
                    url: visit.url,
                    title: visit.title,
                    kind: "history".to_owned(),
                });
            }
        }
        entries.truncate(limit);
        Ok(entries)
    }

    /// Returns the new bookmark state.
    pub fn toggle_bookmark(&self, url: &str, title: &str) -> Result<bool, StorageError> {
        if self.is_bookmarked(url)? {
            self.remove_bookmark(url)?;
            Ok(false)
        } else {
            self.add_bookmark(url, title)?;
            Ok(true)
        }
    }
}

fn unix_time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn storage() -> Storage {
        Storage::open_in_memory().expect("in-memory storage")
    }

    #[test]
    fn history_is_newest_first() {
        let storage = storage();
        storage
            .record_visit_at("https://a.example/", "A", 10)
            .unwrap();
        storage
            .record_visit_at("https://b.example/", "B", 20)
            .unwrap();

        let history = storage.history(10).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].url, "https://b.example/");
        assert_eq!(history[1].url, "https://a.example/");
    }

    #[test]
    fn history_limit_and_clear() {
        let storage = storage();
        for index in 0..5 {
            storage
                .record_visit_at(&format!("https://{index}.example/"), "X", index)
                .unwrap();
        }
        assert_eq!(storage.history(3).unwrap().len(), 3);
        storage.clear_history().unwrap();
        assert!(storage.history(10).unwrap().is_empty());
    }

    #[test]
    fn bookmarks_toggle_and_stay_unique() {
        let storage = storage();
        assert!(!storage.is_bookmarked("https://a.example/").unwrap());
        assert!(storage.toggle_bookmark("https://a.example/", "A").unwrap());
        assert!(storage.is_bookmarked("https://a.example/").unwrap());

        assert!(!storage.add_bookmark("https://a.example/", "A").unwrap());
        assert_eq!(storage.bookmarks(10).unwrap().len(), 1);

        assert!(!storage.toggle_bookmark("https://a.example/", "A").unwrap());
        assert!(!storage.is_bookmarked("https://a.example/").unwrap());
    }

    #[test]
    fn file_backed_storage_reopens() {
        let path = std::env::temp_dir().join(format!(
            "zolt-storage-{}-{}.db",
            std::process::id(),
            unix_time()
        ));
        {
            let storage = Storage::open(&path).unwrap();
            storage.add_bookmark("https://a.example/", "A").unwrap();
        }
        {
            let storage = Storage::open(&path).unwrap();
            assert_eq!(storage.bookmarks(10).unwrap().len(), 1);
        }
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }
}
