//! Kervana: map markets, judge niches, plan the business. See docs/wiki/architecture/overview.md.
pub mod ai;
pub mod db;
pub mod evaluate;
pub mod export;
pub mod import;
pub mod notes;
pub mod seed;
pub mod tree;
pub mod ui;

use rusqlite::{Connection, OpenFlags};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// The same folder earlier versions used, so an existing map just opens.
pub fn data_folder() -> Result<PathBuf, String> {
    let folder = dirs::data_dir().ok_or("There is no data folder on this system")?;
    Ok(folder.join("com.kervana.cartography"))
}

/// KERVANA_DB points the app at another file, for testing.
pub fn database_path() -> Result<PathBuf, String> {
    match std::env::var_os("KERVANA_DB") {
        Some(path) => Ok(path.into()),
        None => Ok(data_folder()?.join("kervana.db")),
    }
}

/// The first versions kept the map in the project folder.
pub fn old_database() -> Option<PathBuf> {
    let here = std::env::current_dir().ok()?;
    let places = here.ancestors().flat_map(|f| [f.join("kervana.db"), f.join("src-tauri/kervana.db")]);
    places.into_iter().find(|p| p.is_file())
}

/// Opens the map, or makes one: a copy of `old` if there is one, the starter map otherwise.
/// Keep the file: it stops a second window from showing an outdated map.
pub fn open(path: &Path, old: Option<PathBuf>) -> Result<(Connection, File), String> {
    let fail = |e: std::io::Error| format!("Can't use {}: {e}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(fail)?;
    }
    // Added to the whole name: a map that is itself called something.lock must not be taken for the lock.
    let lock = File::options().create(true).write(true).truncate(false).open(beside(path, ".lock")).map_err(fail)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return Err("Kervana is already open.".into()),
        Err(fs::TryLockError::Error(e)) => return Err(fail(e)),
    }
    if let Some(old) = old.filter(|_| !path.exists()) {
        // A copy, so the old one stays as a backup.
        copy(&old, path).map_err(|e| format!("Can't copy the map from {}: {e}", old.display()))?;
    }
    let prepare = || -> Result<Connection, Box<dyn std::error::Error>> {
        let conn = Connection::open(path)?;
        db::init_tables(&conn)?;
        seed::seed_database(&conn)?;
        evaluate::refresh_scores(&conn)?;
        Ok(conn)
    };
    let conn = prepare().map_err(|e| format!("Can't open {}: {e}", path.display()))?;
    Ok((conn, lock))
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

/// Through SQLite, because the newest changes can still be in a file next to the database.
/// Only a finished copy gets the real name.
fn copy(old: &Path, new: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // A new name every time: SQLite refuses a file that exists, and somebody else's isn't ours to delete.
    let unfinished = beside(new, &format!(".{}.part", db::born()));
    let to = unfinished.to_str().ok_or("the folder's name has characters SQLite can't use")?;
    Connection::open_with_flags(old, OpenFlags::SQLITE_OPEN_READ_ONLY)?.execute("VACUUM INTO ?1", [to])?;
    Ok(fs::rename(unfinished, new)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_map_is_copied_once_and_only_one_window_opens() {
        let folder = std::env::temp_dir().join(format!("kervana-open-{}", std::process::id()));
        let (old, new) = (folder.join("old/kervana.db"), folder.join("new/kervana.db"));
        let name = |c: &Connection| db::get_node(c, "health").unwrap().label;
        let rename = |c: &Connection, to: &str| c.execute("UPDATE nodes SET label = ?1 WHERE id = 'health'", [to]);
        let (conn, lock) = open(&old, None).unwrap();
        rename(&conn, "Mine").unwrap();
        drop((conn, lock));

        let (conn, lock) = open(&new, Some(old.clone())).unwrap();
        assert_eq!(name(&conn), "Mine");
        assert!(open(&new, None).unwrap_err().contains("already open"));
        rename(&conn, "Changed").unwrap();
        drop((conn, lock));
        // The old one is a backup from now on.
        assert_eq!(name(&open(&new, Some(old)).unwrap().0), "Changed");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_copy_has_the_newest_changes_and_a_lock_never_empties_a_map() {
        let folder = std::env::temp_dir().join(format!("kervana-copy-{}", std::process::id()));
        let (old, new) = (folder.join("old.db"), folder.join("map.lock"));
        let (conn, _lock) = open(&old, None).unwrap();
        // Still open, so the change is only in the file next to it.
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;").unwrap();
        conn.execute("UPDATE nodes SET label = 'Newest' WHERE id = 'health'", []).unwrap();
        for _ in 0..2 {
            let (copy, _lock) = open(&new, Some(old.clone())).unwrap();
            assert_eq!(db::get_node(&copy, "health").unwrap().label, "Newest");
            assert_eq!(db::search_nodes(&copy, "newest").unwrap().len(), 1);
        }
        drop((conn, _lock));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
