//! A backup a day in `Backups/` beside the store, the newest 14 kept, as the apps do it.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use axum::Extension;
use axum::extract::State;
use axum::response::Response;
use openboard_core::{CoreError, ProjectStore};
use serde_json::{Value, json};

use crate::accounts::User;
use crate::api::reply;
use crate::auth::admin;
use crate::{App, Server, blocking};

const KEPT: usize = 14;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub async fn daily(app: App) {
    let mut hourly = tokio::time::interval(Duration::from_secs(60 * 60));
    loop {
        hourly.tick().await;
        let app = app.clone();
        let result = blocking(move || {
            let newest = backups(&folder(&app.store_path))?.into_iter().next();
            let age = newest.and_then(|path| SystemTime::now().duration_since(modified(&path)?).ok());
            if age.is_some_and(|age| age < DAY) {
                return Ok(());
            }
            back_up(&app).map(drop)
        })
        .await
        .and_then(|result| result);
        if let Err(error) = result {
            eprintln!("openboard: backup failed: {error}");
        }
    }
}

pub async fn list(State(app): State<App>, Extension(me): Extension<User>) -> Response {
    reply(blocking(move || admin(&me).and_then(|()| describe(&app.store_path))).await)
}

pub async fn create(State(app): State<App>, Extension(me): Extension<User>) -> Response {
    reply(
        blocking(move || {
            admin(&me)?;
            back_up(&app)?;
            describe(&app.store_path)
        })
        .await,
    )
}

fn describe(store_path: &str) -> Result<Value, CoreError> {
    let folder = folder(store_path);
    let files = backups(&folder)?;
    let millis =
        |path: &PathBuf| modified(path)?.duration_since(SystemTime::UNIX_EPOCH).ok().map(|age| age.as_millis() as u64);
    Ok(json!({ "folder": folder, "count": files.len(), "last": files.first().and_then(millis) }))
}

fn folder(store_path: &str) -> PathBuf {
    Path::new(store_path).with_file_name("Backups")
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

/// Newest first; the names sort by time.
fn backups(folder: &Path) -> Result<Vec<PathBuf>, CoreError> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            name.starts_with("OpenBoard ") && name.ends_with(".json")
        })
        .collect();
    files.sort_unstable_by(|a, b| b.cmp(a));
    Ok(files)
}

/// Through its own connection, so a long export doesn't hold up the page.
pub fn back_up(app: &Server) -> Result<PathBuf, CoreError> {
    let store = ProjectStore::open(app.store_path.clone())?;
    let folder = folder(&app.store_path);
    std::fs::create_dir_all(&folder)?;
    let path = folder.join(format!("OpenBoard {}.json", chrono::Local::now().format("%Y-%m-%dT%H-%M-%S")));
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, store.export_json()?)?;
    std::fs::rename(&temporary, &path)?;
    for old in backups(&folder)?.iter().skip(KEPT) {
        let _ = std::fs::remove_file(old);
    }
    // Only the newest accounts: an older copy would let removed people back in.
    let accounts = folder.join("accounts.sqlite");
    let temporary = folder.join("accounts.sqlite.tmp");
    let _ = std::fs::remove_file(&temporary);
    app.accounts.back_up(&temporary)?;
    std::fs::rename(&temporary, &accounts)?;
    store.back_up_attachments(true)?;
    Ok(path)
}
