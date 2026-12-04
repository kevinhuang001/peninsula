use super::model::{Download, DownloadState};
use rusqlite::{types::ValueRef, Connection, OpenFlags};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub fn read(path: &Path, browser: &'static str) -> rusqlite::Result<Vec<Download>> {
    super::database::read_with_fallback(path, |snapshot| read_database(snapshot, path, browser))
}

fn read_database(
    snapshot: &Path,
    path: &Path,
    browser: &'static str,
) -> rusqlite::Result<Vec<Download>> {
    let db = Connection::open_with_flags(
        snapshot,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(Duration::from_millis(100))?;
    let mut query = db.prepare("SELECT id, current_path, target_path, received_bytes, state FROM downloads ORDER BY start_time DESC LIMIT 100")?;
    let rows = query.query_map([], |row| {
        let id: i64 = row.get(0)?;
        let current = decode_path(row.get_ref(1)?);
        let target = decode_path(row.get_ref(2)?);
        let received: i64 = row.get(3)?;
        let state: i64 = row.get(4)?;
        let state = match state {
            0 => DownloadState::Active,
            1 => DownloadState::Complete,
            _ => DownloadState::Failed,
        };
        let received = if state == DownloadState::Active {
            std::fs::metadata(&current)
                .map(|m| m.len())
                .unwrap_or(received.max(0) as u64)
        } else {
            received.max(0) as u64
        };
        Ok(Download {
            id: format!("{}:{id}", path.display()),
            browser,
            path: if target.as_os_str().is_empty() {
                current
            } else {
                target
            },
            received,
            bytes_per_second: 0.0,
            state,
        })
    })?;
    rows.collect()
}

fn decode_path(value: ValueRef<'_>) -> PathBuf {
    match value {
        ValueRef::Text(bytes) => PathBuf::from(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Blob(bytes) => {
            #[cfg(target_os = "windows")]
            {
                let words: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                PathBuf::from(String::from_utf16_lossy(&words))
            }
            #[cfg(not(target_os = "windows"))]
            {
                PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
            }
        }
        _ => PathBuf::new(),
    }
}

#[cfg(test)]
mod tests;
