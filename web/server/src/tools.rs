//! The agent tools (`core/src/agent.rs`) for many people: `openboard-cli` and MCP clients call them
//! under a token. The core's tools take names (`WEB`, `WEB-12`) and see every project, so each name is
//! looked up among the person's own projects first and handed on in its one exact form.

use std::sync::Arc;

use axum::extract::State;
use axum::response::Response;
use axum::{Extension, Json};
use openboard_core::{CoreError, NewProject, ProjectStore, ThemeMode, agent};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::access::Access;
use crate::accounts::{User, invalid};
use crate::api::reply;
use crate::auth::Actor;
use crate::{App, Server, blocking};

#[derive(Deserialize)]
pub struct ToolCall {
    tool: String,
    #[serde(default)]
    args: Map<String, Value>,
}

/// `POST /api/tool`, for `openboard-cli`.
pub async fn call(
    State(app): State<App>,
    Extension(me): Extension<User>,
    Extension(Actor(actor)): Extension<Actor>,
    Json(call): Json<ToolCall>,
) -> Response {
    reply(blocking(move || run(&app, &me, &actor, &call.tool, call.args)).await)
}

/// How History names a tool's work: `claude (sam)`. People can't have parentheses in their names, so
/// a client can't pass for someone else.
pub fn actor(client: &str, user: &User) -> String {
    let client: String = client.chars().filter(|c| !c.is_control() && !"()".contains(*c)).take(40).collect();
    let client = client.trim();
    format!("{} ({})", if client.is_empty() { "agent" } else { client }, user.name)
}

/// Whether something under this name in History or a log is this person's, by hand or through a client.
pub fn wrote(user: &User, actor: &str) -> bool {
    actor == user.name || actor.ends_with(&format!(" ({})", user.name))
}

pub fn run(
    app: &Server,
    user: &User,
    actor: &str,
    tool: &str,
    mut args: Map<String, Value>,
) -> Result<Value, CoreError> {
    let access = app.access(user)?;
    let store = app.store_for(actor)?;
    let result = match tool {
        "list_projects" => return list_projects(&access, &store),
        "search_tasks" => return search(&access, &store, &args),
        "next_task" if !given(&args, "project") => return next_task(&access, &store, &args),

        "list_tasks" | "next_task" | "create_task" | "create_tasks" | "create_label" | "create_module"
        | "create_lane" | "update_lane" | "update_label" | "update_module" => {
            let project = access.named(text(&args, "project")?)?;
            args.insert("project".into(), json!(project.key));
            agent::call(&store, tool, &Value::Object(args))?
        }
        "update_project" | "set_project_repository" => {
            let project = access.named(text(&args, "project")?)?;
            access.owner(&project.id)?;
            if tool == "set_project_repository" && !user.admin {
                return Err(invalid("Only an admin can link a repository on the server."));
            }
            args.insert("project".into(), json!(project.key));
            agent::call(&store, tool, &Value::Object(args))?
        }
        "create_project" => {
            let project = app.create_project(user, actor, draft(&args)?)?;
            json!({ "key": project.key, "name": project.name, "icon": project.icon, "color": project.color })
        }
        // The command reads the file; its content comes instead of the path.
        "import_file" => {
            let project = access.named(text(&args, "project")?)?;
            let imported = store.import_external(project.id, text(&args, "content")?.to_string())?;
            json!({ "project": project.key, "imported": imported })
        }

        "get_task" | "list_attachments" | "get_log" => {
            let name = access.task_name(text(&args, "id")?)?;
            args.insert("id".into(), json!(name));
            let mut answer = agent::call(&store, tool, &Value::Object(args))?;
            for_client(&access, &name, &mut answer);
            return Ok(answer);
        }
        "add_log" => {
            // The core would read them from this machine's disk.
            if args.remove("files").is_some_and(|files| !files.is_null() && files != json!([])) {
                return Err(invalid(
                    "This server can't read files on your machine. Send the entry and its files with \
                     `openboard-cli log WEB-12 \"TEXT\" --file PATH`. Or add the entry without files, then POST each \
                     file's bytes to /api/tasks/WEB-12/attachments?filename=NAME&log=ENTRY_ID with your token.",
                ));
            }
            let name = access.task_name(text(&args, "id")?)?;
            args.insert("id".into(), json!(name));
            agent::call(&store, tool, &Value::Object(args))?
        }
        "update_task" | "claim_task" | "release_task" | "archive_task" | "restore_task" | "unlink_task"
        | "remove_attachment" | "delete_task" => {
            let name = access.task_name(text(&args, "id")?)?;
            args.insert("id".into(), json!(name));
            agent::call(&store, tool, &Value::Object(args))?
        }
        "link_task" => {
            args.insert("id".into(), json!(access.task_name(text(&args, "id")?)?));
            if !text(&args, "kind")?.trim().eq_ignore_ascii_case("evidence") {
                args.insert("target".into(), json!(access.task_name(text(&args, "target")?)?));
            }
            agent::call(&store, tool, &Value::Object(args))?
        }
        "get_history" => {
            // The core takes anything with a dash for a task.
            let id = text(&args, "id")?;
            let name = if id.contains('-') { access.task_name(id)? } else { access.named(id)?.key };
            args.insert("id".into(), json!(name));
            return agent::call(&store, tool, &Value::Object(args));
        }
        "restore_change" => {
            access.change(text(&args, "change")?)?;
            agent::call(&store, tool, &Value::Object(args))?
        }
        _ => return Err(invalid(format!("'{tool}' isn't available on a server."))),
    };
    if !["list_tasks", "next_task"].contains(&tool) {
        app.changed();
    }
    Ok(result)
}

fn text<'a>(args: &'a Map<String, Value>, name: &str) -> Result<&'a str, CoreError> {
    let value = args.get(name).and_then(Value::as_str).filter(|value| !value.trim().is_empty());
    value.ok_or_else(|| invalid(format!("'{name}' is required.")))
}

fn given(args: &Map<String, Value>, name: &str) -> bool {
    // Anything but a missing or blank one, so that a number can't slip past as "not given".
    args.get(name).is_some_and(|value| !value.is_null() && value.as_str().is_none_or(|value| !value.trim().is_empty()))
}

fn list_projects(access: &Access, store: &Arc<ProjectStore>) -> Result<Value, CoreError> {
    let keys: Vec<String> = access.projects()?.into_iter().map(|project| project.key).collect();
    let mut answer = agent::call(store, "list_projects", &json!({}))?;
    if let Some(projects) = answer.as_array_mut() {
        let place = |project: &Value| keys.iter().position(|key| project["key"] == key.as_str());
        projects.retain(|project| place(project).is_some());
        projects.sort_by_key(place);
        for project in projects {
            let membership = access.named(project["key"].as_str().unwrap_or_default())?.id;
            let membership = access.memberships.iter().find(|other| other.project_id == membership);
            project["role"] = json!(if membership.is_some_and(|m| m.owner) { "owner" } else { "member" });
        }
    }
    Ok(answer)
}

fn search(access: &Access, store: &Arc<ProjectStore>, args: &Map<String, Value>) -> Result<Value, CoreError> {
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(20).min(100) as usize;
    let projects = access.projects()?;
    let found = store.search(text(args, "query")?.to_string(), u32::MAX)?;
    let mut results = Vec::new();
    for task in found.tasks {
        if results.len() == limit {
            break;
        }
        let Some(project) = projects.iter().find(|project| project.id == task.project_id) else { continue };
        let id = format!("{}-{}", project.key, task.number);
        let Value::Object(mut item) = agent::call(store, "get_task", &json!({ "id": id }))? else { continue };
        // As the core's own search answers: short, and saying whether there is more to read.
        for long in [
            "notes",
            "history",
            "links",
            "outside_links",
            "attachments",
            "log",
            "log_total",
            "created_at",
            "completed_at",
        ] {
            item.remove(long);
        }
        if !task.notes.is_empty() {
            item.insert("has_notes".into(), json!(true));
        }
        results.push(Value::Object(item));
    }
    Ok(json!(results))
}

/// The best of each project's next items, by the core's rule: priority, due date, then age.
fn next_task(access: &Access, store: &Arc<ProjectStore>, args: &Map<String, Value>) -> Result<Value, CoreError> {
    let mut best: Option<((usize, bool, String, i64), Value)> = None;
    for project in access.projects()?.into_iter().filter(|project| !project.archived) {
        let mut args = args.clone();
        args.insert("project".into(), json!(project.key));
        // Across projects, one without the label or module asked for just has nothing to offer.
        let task = match agent::call(store, "next_task", &Value::Object(args)) {
            Ok(Value::Null) | Err(CoreError::InvalidInput { .. }) => continue,
            answer => answer?,
        };
        let rank = ["urgent", "high", "medium", "low"].iter().position(|priority| task["priority"] == *priority);
        let due = task["due"].as_str().unwrap_or_default().to_string();
        let key = (rank.unwrap_or(4), due.is_empty(), due, task["created_at"].as_i64().unwrap_or(i64::MAX));
        if best.as_ref().is_none_or(|(least, _)| key < *least) {
            best = Some((key, task));
        }
    }
    Ok(best.map_or(Value::Null, |(_, task)| task))
}

/// What the core says about one machine, for another: a place to download a file instead of its path
/// on the server, and no links to projects this person doesn't have.
fn for_client(access: &Access, name: &str, answer: &mut Value) {
    if let Some(links) = answer.get_mut("links").and_then(Value::as_array_mut) {
        links.retain(|link| {
            link["kind"] == "evidence" || link["target"].as_str().is_some_and(|target| access.task_name(target).is_ok())
        });
    }
    for entry in answer.get_mut("log").and_then(Value::as_array_mut).into_iter().flatten() {
        downloads(name, entry.get_mut("files"));
    }
    downloads(name, if answer.is_array() { Some(answer) } else { answer.get_mut("attachments") });
}

fn downloads(name: &str, files: Option<&mut Value>) {
    let files = files.and_then(Value::as_array_mut).into_iter().flatten();
    for file in files.filter_map(Value::as_object_mut) {
        file.remove("path");
        let id = file.get("id").and_then(Value::as_str).unwrap_or_default();
        file.insert("download".into(), json!(format!("/api/tasks/{name}/attachments/{id}")));
    }
}

fn draft(args: &Map<String, Value>) -> Result<NewProject, CoreError> {
    const COLORS: [&str; 8] = ["indigo", "blue", "teal", "green", "orange", "pink", "purple", "red"];
    let optional = |name: &str| args.get(name).and_then(Value::as_str).unwrap_or_default().trim().to_string();
    let color = optional("color").to_lowercase();
    if !color.is_empty() && !COLORS.contains(&color.as_str()) {
        return Err(invalid(format!("Unknown project color '{color}'. Use one of: {}.", COLORS.join(", "))));
    }
    Ok(NewProject {
        name: text(args, "name")?.to_string(),
        key: optional("key"),
        icon: optional("icon"),
        color,
        theme_colors: Vec::new(),
        theme_mode: ThemeMode::Auto,
        theme_intensity: 50,
        theme_grain: 0,
    })
}
