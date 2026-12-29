//! The JSON API the page uses: the store's methods by name, through the core's
//! `ffi.rs`, each checked against the person's projects first. A method without a rule is refused, so
//! a new one in the core is closed until someone decides who may call it.

use std::convert::Infallible;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use futures_util::{Stream, stream};
use openboard_core::{CoreError, ImportMode, NewProject, Priority, SwimlaneMove};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::{Access, Thing};
use crate::accounts::{User, invalid};
use crate::{App, Server, blocking};

/// Methods that only read. Everything else announces a change to the open pages.
const READS: &[&str] = &[
    "archived_tasks",
    "attachments",
    "blocked_task_ids",
    "commit_details",
    "item_links",
    "labels",
    "lanes",
    "modules",
    "outside_links",
    "pins",
    "project_repository",
    "projects",
    "search",
    "suggest_project_key",
    "task",
    "task_history",
    "task_log",
    "tasks",
];

#[derive(Deserialize)]
pub struct Call {
    method: String,
    #[serde(default)]
    args: Value,
}

type Me = Extension<User>;

pub async fn call(State(app): State<App>, me: Me, Json(call): Json<Call>) -> Response {
    let answer = blocking(move || {
        let answer = app.access(&me).map_or_else(|error| error_value(&error), |access| run(&app, &access, &call));
        if answer.get("ok").is_some() && !READS.contains(&call.method.as_str()) {
            if call.method == "delete_project"
                && let Err(error) = app.reconcile()
            {
                return error_value(&error);
            }
            app.changed();
        }
        answer
    });
    answer.await.map_or_else(|error| failure(&error), |answer| Json(answer).into_response())
}

/// Several reads in one request, so a page loads in one round trip. Answers come in order.
pub async fn batch(State(app): State<App>, me: Me, Json(calls): Json<Vec<Call>>) -> Response {
    if let Some(call) = calls.iter().find(|call| !READS.contains(&call.method.as_str())) {
        return failure(&invalid(format!("'{}' can't be part of a batch.", call.method)));
    }
    reply(
        blocking(move || {
            let access = app.access(&me)?;
            Ok(calls.iter().map(|call| run(&app, &access, call)).collect::<Vec<_>>())
        })
        .await,
    )
}

/// One event now and one after every change; the page reloads what it shows. The event says nothing
/// about what changed, so it can go to everyone.
pub async fn events(State(app): State<App>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut changes = app.changes.subscribe();
    changes.mark_changed();
    let events = stream::unfold(changes, |mut changes| async move {
        changes.changed().await.ok()?;
        let count = *changes.borrow_and_update();
        Some((Ok(Event::default().event("change").data(count.to_string())), changes))
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

fn run(app: &Server, access: &Access, call: &Call) -> Value {
    let (method, args) = (call.method.as_str(), &call.args);
    let answer = own_method(app, access, method, args).unwrap_or_else(|| {
        permit(access, method, args)?;
        let store = app.store_for(&access.user.name)?;
        Ok(match method {
            // Two the C ABI has no case for.
            "move_task_to_swimlane" => {
                let drop: MoveToRow = parse(args)?;
                let moved = store.move_task_to_swimlane(drop.id, drop.lane_id, drop.index, drop.row.map(Into::into))?;
                json!({ "ok": moved })
            }
            "set_module_archived" => {
                let archive: ArchiveModule = parse(args)?;
                json!({ "ok": store.set_module_archived(archive.id, archive.archived)? })
            }
            _ => openboard_core::ffi::call(&store, method, args),
        })
    });
    answer.unwrap_or_else(|error| error_value(&error))
}

/// Methods that answer differently for each person, or that make or fill projects.
fn own_method(app: &Server, access: &Access, method: &str, args: &Value) -> Option<Result<Value, CoreError>> {
    let result = match method {
        "projects" => projects(access),
        "search" => search(access, args),
        "task" => task(access, args),
        "suggest_project_key" => {
            text(args, "name").and_then(|name| app.store.suggest_project_key(name.into())).map(Value::from)
        }
        "create_project_from" => parse::<Draft>(args)
            .and_then(|args| app.create_project(access.user, &access.user.name, args.draft))
            .map(|made| json!(made)),
        "move_project" => move_project(app, access, args).map(Value::from),
        // An import can overwrite anything it names by id, whoever's it is.
        "import_json" if access.user.admin => import(app, args),
        "import_json" => Err(invalid("Only an admin can import a whole export file.")),
        _ => return None,
    };
    Some(result.map(|value| json!({ "ok": value })))
}

/// Whether this person may make this call.
fn permit(access: &Access, method: &str, args: &Value) -> Result<(), CoreError> {
    match method {
        "archived_tasks" | "blocked_task_ids" | "commit_details" | "create_label" | "create_lane" | "create_module"
        | "import_external" | "labels" | "lanes" | "modules" | "pins" | "project_repository" | "tasks" => {
            access.project(text(args, "project_id")?)
        }
        "add_log_entry" | "attachments" | "item_links" | "outside_links" | "set_task_labels" | "task_history"
        | "task_log" => access.thing(Thing::Task, text(args, "task_id")?),
        "archive_task" | "delete_task" | "move_task" | "move_task_to_swimlane" | "release_task" | "restore_task" => {
            access.thing(Thing::Task, text(args, "id")?)
        }
        "set_task_commit" | "update_task_from" => access.thing(Thing::Task, text(&args["task"], "id")?),
        "create_item_link" => {
            access.thing(Thing::Task, text(args, "source_item")?)?;
            // Null for evidence; the core checks that the kind and the target go together.
            if args["target_item"].is_null() { Ok(()) } else { access.thing(Thing::Task, text(args, "target_item")?) }
        }
        "create_task" => access.thing(Thing::Lane, text(args, "lane_id")?),
        "delete_lane" | "move_lane" | "rename_lane" | "set_lane_status" => access.thing(Thing::Lane, text(args, "id")?),
        "update_label" => access.thing(Thing::Label, text(&args["label"], "id")?),
        "delete_label" => access.thing(Thing::Label, text(args, "id")?),
        "update_module" => access.thing(Thing::Module, text(&args["module"], "id")?),
        "delete_module" | "set_module_archived" => access.thing(Thing::Module, text(args, "id")?),
        "pin_item" | "unpin_item" => match text(args, "kind")? {
            "task" => access.thing(Thing::Task, text(args, "item_id")?),
            "module" => access.thing(Thing::Module, text(args, "item_id")?),
            other => Err(invalid(format!("A {other} can't be pinned here."))),
        },
        "move_pin" => access.thing(Thing::Pin, text(args, "id")?),
        "remove_attachment" => access.thing(Thing::Attachment, text(args, "id")?),
        "delete_log_entry" => access.thing(Thing::LogEntry, text(args, "id")?),
        "delete_item_link" => access.thing(Thing::Link, text(args, "id")?),
        "restore_change" => access.change(text(args, "change")?),
        "delete_project" | "set_project_archived" => access.owner(text(args, "id")?),
        "save_project_settings" => {
            let id = text(&args["project"], "id")?;
            access.owner(id)?;
            // The path is one on the server, which only its admin knows and may point git at.
            let now = access.store.project_repository(id.to_string())?.unwrap_or_default();
            if !access.user.admin && args["repository"].as_str().unwrap_or_default() != now {
                return Err(invalid("Only an admin can link a repository on the server."));
            }
            Ok(())
        }
        _ => Err(invalid(format!("'{method}' isn't available in the web app."))),
    }
}

fn text<'a>(args: &'a Value, name: &str) -> Result<&'a str, CoreError> {
    args.get(name).and_then(Value::as_str).ok_or_else(|| invalid(format!("'{name}' is required.")))
}

fn parse<T: serde::de::DeserializeOwned>(args: &Value) -> Result<T, CoreError> {
    serde_json::from_value(args.clone()).map_err(|error| invalid(error.to_string()))
}

/// Each project with what this person is there and how many others have it.
fn projects(access: &Access) -> Result<Value, CoreError> {
    let projects = access.projects()?.into_iter().map(|project| {
        let membership = access.memberships.iter().find(|membership| membership.project_id == project.id);
        let mut value = json!(project);
        value["owner"] = json!(membership.is_some_and(|membership| membership.owner));
        value["people"] = json!(membership.map_or(1, |membership| membership.people));
        value
    });
    Ok(projects.collect())
}

/// Null for a task there isn't, or that isn't this person's: links can lead to both.
fn task(access: &Access, args: &Value) -> Result<Value, CoreError> {
    let id = text(args, "id")?;
    match access.thing(Thing::Task, id) {
        Ok(()) => Ok(json!(access.store.task(id.to_string())?)),
        Err(CoreError::NotFound { .. }) => Ok(Value::Null),
        Err(error) => Err(error),
    }
}

fn search(access: &Access, args: &Value) -> Result<Value, CoreError> {
    const MAX_OTHERS: usize = 8;
    let query = text(args, "query")?;
    let limit = args["limit"].as_u64().unwrap_or(20) as usize;
    // Everyone's, then this person's: a limit before the filter could leave nothing of theirs.
    let mut tasks = access.store.search(query.to_string(), u32::MAX)?.tasks;
    tasks.retain(|task| access.has(&task.project_id));
    tasks.truncate(limit);
    // The core stops after a few projects and modules whatever the limit, so those are found here.
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let matches = |name: &str| !words.is_empty() && words.iter().all(|word| name.to_lowercase().contains(word));
    let (mut projects, mut modules) = (Vec::new(), Vec::new());
    for project in access.projects()?.into_iter().filter(|project| !project.archived) {
        modules.extend(access.store.modules(project.id.clone())?.into_iter().filter(|module| matches(&module.name)));
        if matches(&format!("{} {}", project.name, project.key)) {
            projects.push(project);
        }
    }
    projects.truncate(MAX_OTHERS);
    modules.truncate(MAX_OTHERS);
    Ok(json!({ "projects": projects, "tasks": tasks, "modules": modules }))
}

fn move_project(app: &Server, access: &Access, args: &Value) -> Result<(), CoreError> {
    let id = text(args, "id")?;
    access.project(id)?;
    let shown: Vec<String> =
        access.projects()?.into_iter().filter(|project| !project.archived).map(|project| project.id).collect();
    let index = args["index"].as_u64().unwrap_or(u64::MAX) as usize;
    app.accounts.move_project(access.user, id, index, &shown)
}

fn import(app: &Server, args: &Value) -> Result<Value, CoreError> {
    let args: Import = parse(args)?;
    let _guard = app.owning();
    let summary = app.store_for("")?.import_json(args.json, args.mode)?;
    app.reconcile_held()?;
    Ok(json!(summary))
}

#[derive(Deserialize)]
struct Draft {
    draft: NewProject,
}

#[derive(Deserialize)]
struct Import {
    json: String,
    mode: ImportMode,
}

#[derive(Deserialize)]
struct ArchiveModule {
    id: String,
    archived: bool,
}

#[derive(Deserialize)]
struct MoveToRow {
    id: String,
    lane_id: String,
    index: u32,
    row: Option<SwimRow>,
}

/// `SwimlaneMove` as JSON; the core's own type isn't deserializable.
#[derive(Deserialize)]
#[serde(tag = "by", rename_all = "lowercase")]
enum SwimRow {
    Module { module_id: Option<String> },
    Priority { priority: Priority },
    Label { from: Option<String>, to: Option<String> },
}

impl From<SwimRow> for SwimlaneMove {
    fn from(row: SwimRow) -> Self {
        match row {
            SwimRow::Module { module_id } => Self::Module { module_id },
            SwimRow::Priority { priority } => Self::Priority { priority },
            SwimRow::Label { from, to } => Self::Label { from_label_id: from, to_label_id: to },
        }
    }
}

// ---- sharing ----

pub async fn members(State(app): State<App>, me: Me, Path(project): Path<String>) -> Response {
    reply(
        blocking(move || {
            app.access(&me)?.project(&project)?;
            app.accounts.members(&project)
        })
        .await,
    )
}

#[derive(Deserialize)]
pub struct Share {
    name: String,
    owner: bool,
}

pub async fn share(State(app): State<App>, me: Me, Path(project): Path<String>, Json(share): Json<Share>) -> Response {
    reply(
        blocking(move || {
            app.access(&me)?.owner(&project)?;
            app.accounts.share(&project, &share.name, share.owner)?;
            app.changed();
            app.accounts.members(&project)
        })
        .await,
    )
}

/// An owner takes someone off a project; anyone can take themselves off.
pub async fn unshare(State(app): State<App>, me: Me, Path((project, name)): Path<(String, String)>) -> Response {
    reply(
        blocking(move || {
            let access = app.access(&me)?;
            if name == me.name {
                access.project(&project)?
            } else {
                access.owner(&project)?
            }
            app.accounts.unshare(&project, &name)?;
            app.changed();
            app.accounts.members(&project)
        })
        .await,
    )
}

// ---- answers ----

/// The same shape and kinds as `ffi.rs`.
fn error_value(error: &CoreError) -> Value {
    let kind = match error {
        CoreError::Storage { .. } => "storage",
        CoreError::NotFound { .. } => "not_found",
        CoreError::InvalidInput { .. } => "invalid_input",
        CoreError::Import { .. } => "import",
    };
    json!({ "error": { "kind": kind, "message": error.to_string() } })
}

pub fn failure(error: &CoreError) -> Response {
    let status = match error {
        CoreError::Storage { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        CoreError::NotFound { .. } => StatusCode::NOT_FOUND,
        CoreError::InvalidInput { .. } | CoreError::Import { .. } => StatusCode::BAD_REQUEST,
    };
    (status, Json(error_value(error))).into_response()
}

/// `{"ok": …}` or the error with its status.
pub fn reply<T: Serialize>(result: Result<Result<T, CoreError>, CoreError>) -> Response {
    match result.and_then(|result| result) {
        Ok(value) => Json(json!({ "ok": value })).into_response(),
        Err(error) => failure(&error),
    }
}
