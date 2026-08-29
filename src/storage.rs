use crate::{
    error::CoreResult,
    model::{Download, DownloadState, Favorite, HistoryEntry, Session, Settings, Tab},
};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub struct Store {
    root: PathBuf,
    connection: Connection,
}

impl Store {
    pub fn open(root: impl AsRef<Path>) -> CoreResult<Self> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        let connection = Connection::open(root.join("browser.sqlite3"))?;
        connection.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);
            INSERT INTO schema_version(version) SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM schema_version);
            CREATE TABLE IF NOT EXISTS settings (id INTEGER PRIMARY KEY CHECK(id = 1), homepage TEXT NOT NULL, search_engine TEXT NOT NULL, download_dir TEXT NOT NULL, restore_session INTEGER NOT NULL, zoom REAL NOT NULL);
            CREATE TABLE IF NOT EXISTS favorites (id TEXT PRIMARY KEY, parent_id TEXT, title TEXT NOT NULL, url TEXT NOT NULL, position INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS history (id TEXT PRIMARY KEY, url TEXT NOT NULL UNIQUE, title TEXT NOT NULL, visited_at INTEGER NOT NULL, visit_count INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS downloads (id TEXT PRIMARY KEY, url TEXT NOT NULL, filename TEXT NOT NULL, path TEXT NOT NULL, state TEXT NOT NULL, bytes_total INTEGER, bytes_received INTEGER NOT NULL, created_at INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS sessions (id INTEGER PRIMARY KEY CHECK(id = 1), tabs_json TEXT NOT NULL, active_tab_id TEXT);")?;
        Ok(Self { root, connection })
    }
    pub fn database_path(&self) -> PathBuf {
        self.root.join("browser.sqlite3")
    }
    pub fn settings(&self) -> CoreResult<Settings> {
        Ok(self.connection.query_row("SELECT homepage, search_engine, download_dir, restore_session, zoom FROM settings WHERE id=1", [], |r| Ok(Settings { homepage:r.get(0)?, search_engine:r.get(1)?, download_dir:r.get(2)?, restore_session:r.get::<_,i64>(3)? != 0, zoom:r.get(4)? })) .optional()?.unwrap_or_default())
    }
    pub fn save_settings(&self, v: &Settings) -> CoreResult<()> {
        self.connection.execute("INSERT INTO settings VALUES (1,?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET homepage=excluded.homepage, search_engine=excluded.search_engine, download_dir=excluded.download_dir, restore_session=excluded.restore_session, zoom=excluded.zoom", params![v.homepage,v.search_engine,v.download_dir,v.restore_session as i64,v.zoom])?;
        Ok(())
    }
    pub fn favorites(&self) -> CoreResult<Vec<Favorite>> {
        let mut s = self.connection.prepare(
            "SELECT id,parent_id,title,url,position FROM favorites ORDER BY position,id",
        )?;
        let rows = s.query_map([], |r| {
            Ok(Favorite {
                id: parse_uuid(r.get::<_, String>(0)?)?,
                parent_id: r.get::<_, Option<String>>(1)?.map(parse_uuid).transpose()?,
                title: r.get(2)?,
                url: r.get(3)?,
                position: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
    pub fn save_favorites(&self, values: &[Favorite]) -> CoreResult<()> {
        let tx = self.connection.unchecked_transaction()?;
        tx.execute("DELETE FROM favorites", [])?;
        for v in values {
            tx.execute(
                "INSERT INTO favorites VALUES (?1,?2,?3,?4,?5)",
                params![
                    v.id.to_string(),
                    v.parent_id.map(|x| x.to_string()),
                    v.title,
                    v.url,
                    v.position
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn history(&self) -> CoreResult<Vec<HistoryEntry>> {
        let mut s = self.connection.prepare(
            "SELECT id,url,title,visited_at,visit_count FROM history ORDER BY visited_at DESC",
        )?;
        let rows = s.query_map([], |r| {
            Ok(HistoryEntry {
                id: parse_uuid(r.get::<_, String>(0)?)?,
                url: r.get(1)?,
                title: r.get(2)?,
                visited_at: r
                    .get::<_, i64>(3)?
                    .try_into()
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                visit_count: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
    pub fn save_history(&self, values: &[HistoryEntry]) -> CoreResult<()> {
        let tx = self.connection.unchecked_transaction()?;
        tx.execute("DELETE FROM history", [])?;
        for v in values {
            tx.execute(
                "INSERT INTO history VALUES (?1,?2,?3,?4,?5)",
                params![
                    v.id.to_string(),
                    v.url,
                    v.title,
                    i64::try_from(v.visited_at).map_err(|_| {
                        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "timestamp overflow",
                        )))
                    })?,
                    v.visit_count
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn clear_history(&self) -> CoreResult<()> {
        self.connection.execute("DELETE FROM history", [])?;
        Ok(())
    }
    pub fn downloads(&self) -> CoreResult<Vec<Download>> {
        let mut s=self.connection.prepare("SELECT id,url,filename,path,state,bytes_total,bytes_received,created_at FROM downloads ORDER BY created_at DESC")?;
        let rows = s.query_map([], |r| {
            Ok(Download {
                id: parse_uuid(r.get::<_, String>(0)?)?,
                url: r.get(1)?,
                filename: r.get(2)?,
                path: r.get(3)?,
                state: parse_state(&r.get::<_, String>(4)?)?,
                bytes_total: r
                    .get::<_, Option<i64>>(5)?
                    .map(|v| v.try_into().map_err(|_| rusqlite::Error::InvalidQuery))
                    .transpose()?,
                bytes_received: r
                    .get::<_, i64>(6)?
                    .try_into()
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                created_at: r
                    .get::<_, i64>(7)?
                    .try_into()
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
    pub fn save_downloads(&self, values: &[Download]) -> CoreResult<()> {
        let tx = self.connection.unchecked_transaction()?;
        tx.execute("DELETE FROM downloads", [])?;
        for v in values {
            tx.execute(
                "INSERT INTO downloads VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    v.id.to_string(),
                    v.url,
                    v.filename,
                    v.path,
                    state_name(&v.state),
                    v.bytes_total.map(i64::try_from).transpose().map_err(|_| {
                        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "byte count overflow",
                        )))
                    })?,
                    i64::try_from(v.bytes_received).map_err(|_| {
                        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "byte count overflow",
                        )))
                    })?,
                    i64::try_from(v.created_at).map_err(|_| {
                        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "timestamp overflow",
                        )))
                    })?
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn clear_downloads(&self) -> CoreResult<()> {
        self.connection.execute("DELETE FROM downloads", [])?;
        Ok(())
    }
    pub fn load_session(&self) -> CoreResult<Option<Session>> {
        let row = self
            .connection
            .query_row(
                "SELECT tabs_json,active_tab_id FROM sessions WHERE id=1",
                [],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()?;
        row.map(|(tabs, active)| {
            Ok(Session {
                tabs: serde_json::from_str(&tabs)?,
                active_tab_id: active.map(parse_uuid).transpose()?,
            })
        })
        .transpose()
    }
    pub fn save_session(&self, tabs: &[Tab], active: Option<Uuid>) -> CoreResult<()> {
        self.connection.execute("INSERT INTO sessions VALUES (1,?1,?2) ON CONFLICT(id) DO UPDATE SET tabs_json=excluded.tabs_json, active_tab_id=excluded.active_tab_id",params![serde_json::to_string(tabs)?,active.map(|x|x.to_string())])?;
        Ok(())
    }
    pub fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}

fn parse_uuid(value: String) -> rusqlite::Result<Uuid> {
    Uuid::parse_str(&value).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}
fn state_name(v: &DownloadState) -> &'static str {
    match v {
        DownloadState::Pending => "pending",
        DownloadState::InProgress => "in_progress",
        DownloadState::Completed => "completed",
        DownloadState::Cancelled => "cancelled",
        DownloadState::Failed => "failed",
    }
}
fn parse_state(v: &str) -> rusqlite::Result<DownloadState> {
    match v {
        "pending" => Ok(DownloadState::Pending),
        "in_progress" => Ok(DownloadState::InProgress),
        "completed" => Ok(DownloadState::Completed),
        "cancelled" => Ok(DownloadState::Cancelled),
        "failed" => Ok(DownloadState::Failed),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}
