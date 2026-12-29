//! Attachments up and down, and the export file: the store's path-taking methods, done with bytes.

use axum::Extension;
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use openboard_core::{Attachment, CoreError};
use serde::Deserialize;
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::accounts::{User, invalid};
use crate::api::{failure, reply};
use crate::auth::Actor;
use crate::{App, blocking, tools};

/// The core's limit (`MAX_ATTACHMENT_BYTES`), checked here too so a larger upload stops early.
const MAX_BYTES: u64 = 100 * 1024 * 1024;

/// What a browser may show in place. Anything else is downloaded: an HTML or SVG file opened here
/// would run as this app.
const SHOWN: &[&str] =
    &["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp", "image/avif", "application/pdf", "text/plain"];

#[derive(Deserialize)]
pub struct Upload {
    filename: String,
    /// The entry of the task's log that the file belongs to.
    log: Option<String>,
}

/// `POST /api/tasks/WEB-12/attachments?filename=notes.pdf` with the file as the body. Takes a task's
/// own id too. With `&log=ENTRY`, the file goes to that entry of the task's log.
pub async fn upload(
    State(app): State<App>,
    Extension(me): Extension<User>,
    Extension(Actor(actor)): Extension<Actor>,
    Path(task): Path<String>,
    Query(upload): Query<Upload>,
    body: Body,
) -> Response {
    let temporary = std::env::temp_dir().join(format!("openboard-upload-{}", uuid::Uuid::new_v4()));
    let result = async {
        // Before the file, so nobody fills the disk for a task that isn't theirs.
        let task_id = blocking({
            let app = app.clone();
            let log = upload.log.clone();
            move || {
                let task_id = app.access(&me)?.task_id(&task)?;
                if let Some(id) = log {
                    let entry = app.store.task_log(task_id.clone())?.into_iter().find(|entry| entry.id == id);
                    let entry = entry.ok_or(CoreError::NotFound { id })?;
                    // An entry is one person's word, so nobody else's files go into it.
                    if !tools::wrote(&me, &entry.actor) {
                        return Err(invalid(
                            "Only who wrote a log entry can add files to it. Add an entry of your own.",
                        ));
                    }
                }
                Ok(task_id)
            }
        })
        .await??;
        receive(body, &temporary).await?;
        let source = temporary.to_string_lossy().into_owned();
        blocking(move || {
            let store = app.store_for(&actor)?;
            let attachment = match upload.log {
                Some(entry) => store.add_log_file(entry, source, Some(upload.filename))?,
                None => store.add_attachment(task_id, source, Some(upload.filename))?,
            };
            app.changed();
            Ok(attachment)
        })
        .await?
    }
    .await;
    let _ = tokio::fs::remove_file(&temporary).await;
    reply(Ok(result))
}

async fn receive(body: Body, path: &std::path::Path) -> Result<(), CoreError> {
    let mut file = tokio::fs::File::create(path).await?;
    let mut chunks = body.into_data_stream();
    let mut size = 0;
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|_| invalid("The upload was cut off."))?;
        size += chunk.len() as u64;
        if size > MAX_BYTES {
            return Err(invalid("Attachments can be up to 100 MB."));
        }
        file.write_all(&chunk).await?;
    }
    Ok(file.flush().await?)
}

pub async fn download(
    State(app): State<App>,
    Extension(me): Extension<User>,
    Path((task, id)): Path<(String, String)>,
    request: Request,
) -> Response {
    let found = blocking(move || -> Result<(Attachment, String), CoreError> {
        let attachment = app
            .store
            .attachments(app.access(&me)?.task_id(&task)?)?
            .into_iter()
            .find(|attachment| attachment.id == id)
            .ok_or(CoreError::NotFound { id })?;
        let path = app.store.attachment_path(attachment.id.clone())?;
        Ok((attachment, path))
    })
    .await
    .and_then(|found| found);
    let (attachment, path) = match found {
        Ok(found) => found,
        Err(error) => return failure(&error),
    };
    let Ok(answer) = ServeFile::new(path).oneshot(request).await;
    let mut response = answer.map(Body::new);
    if response.status() == StatusCode::NOT_FOUND {
        return failure(&CoreError::NotFound { id: attachment.filename });
    }
    let shown = SHOWN.contains(&attachment.mime_type.as_str());
    let kind = if shown { attachment.mime_type.as_str() } else { "application/octet-stream" };
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_str(kind).unwrap_or(HeaderValue::from_static("text/plain")));
    headers.insert(header::CONTENT_DISPOSITION, disposition(shown, &attachment.filename));
    // Stored files never change, but they are for the people of the project only.
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    if attachment.mime_type != "application/pdf" {
        headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; sandbox"));
    }
    response
}

/// The file name as RFC 5987 text, so any script and any quote is safe in the header.
fn disposition(shown: bool, filename: &str) -> HeaderValue {
    let encoded: String = filename
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect();
    let how = if shown { "inline" } else { "attachment" };
    HeaderValue::from_str(&format!("{how}; filename*=UTF-8''{encoded}"))
        .unwrap_or(HeaderValue::from_static("attachment"))
}

#[derive(Deserialize)]
pub struct Export {
    /// The project's id, key, or name.
    project: Option<String>,
}

/// One project for anyone who has it; everything, whoever's it is, for an admin.
pub async fn export(State(app): State<App>, Extension(me): Extension<User>, Query(export): Query<Export>) -> Response {
    let result = blocking(move || -> Result<(String, String), CoreError> {
        let day = chrono::Local::now().format("%Y-%m-%d");
        match export.project {
            None if !me.admin => Err(invalid("Only an admin can export everything. Export a project instead.")),
            None => Ok((format!("OpenBoard {day}.json"), app.store.export_json()?)),
            Some(name) => {
                let access = app.access(&me)?;
                let projects = access.projects()?;
                let project = match projects.into_iter().find(|project| project.id == name) {
                    Some(project) => project,
                    None => access.named(&name)?,
                };
                Ok((format!("{} {day}.json", project.name), app.store.export_project_json(project.id)?))
            }
        }
    })
    .await
    .and_then(|result| result);
    match result {
        Ok((name, json)) => (
            [
                (header::CONTENT_TYPE, HeaderValue::from_static("application/json")),
                (header::CONTENT_DISPOSITION, disposition(false, &name)),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            ],
            json,
        )
            .into_response(),
        Err(error) => failure(&error),
    }
}
