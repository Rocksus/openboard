//! MCP over HTTP (the "streamable HTTP" transport, answering with plain JSON): the tools of
//! `openboard mcp`, for agents on other machines, under a person's token. The server keeps nothing
//! between requests: a session's id carries the client's name, which goes into History, so a restart
//! doesn't end anyone's session.

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use openboard_core::{CoreError, agent};
use serde_json::{Map, Value, json};

use crate::accounts::{User, invalid};
use crate::api::failure;
use crate::{App, Server, blocking, tools};

const SESSION: &str = "mcp-session-id";
const MAX_NAME: usize = 40;

/// Takes a path on the agent's machine, which means nothing here.
const LOCAL_ONLY: &str = "add_attachment";

pub async fn post(
    State(app): State<App>,
    Extension(me): Extension<User>,
    headers: HeaderMap,
    Json(message): Json<Value>,
) -> Response {
    let host = headers.get("host").and_then(|host| host.to_str().ok()).unwrap_or("SERVER").to_string();
    let starts = message["method"] == "initialize";
    let client = if starts {
        message["params"]["clientInfo"]["name"].as_str().unwrap_or("mcp").to_string()
    } else {
        headers.get(SESSION).and_then(|id| client_of(id.to_str().ok()?)).unwrap_or_else(|| "mcp".into())
    };
    let session = starts.then(|| session_id(&client));
    let actor = tools::actor(&client, &me);
    match blocking(move || answer(&app, &me, &actor, &host, &message)).await {
        Ok(answer) => {
            let mut response = match answer {
                Some(answer) => Json(answer).into_response(),
                None => StatusCode::ACCEPTED.into_response(),
            };
            if let Some(id) = session.and_then(|id| HeaderValue::from_str(&id).ok()) {
                response.headers_mut().insert(SESSION, id);
            }
            response
        }
        Err(error) => failure(&error),
    }
}

pub async fn end() -> StatusCode {
    StatusCode::NO_CONTENT
}

/// A random part, then the client's name in hex, since the header takes only plain characters.
fn session_id(client: &str) -> String {
    let name: String = client.chars().take(MAX_NAME).collect();
    let name: String = name.bytes().map(|byte| format!("{byte:02x}")).collect();
    format!("{}.{name}", uuid::Uuid::new_v4())
}

fn client_of(session: &str) -> Option<String> {
    let (_, name) = session.split_once('.')?;
    if !name.is_ascii() || name.len() > MAX_NAME * 8 {
        return None;
    }
    let bytes: Option<Vec<u8>> =
        (0..name.len()).step_by(2).map(|at| u8::from_str_radix(name.get(at..at + 2)?, 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}

/// Answers one message, or each of an array (older protocol versions send those).
fn answer(app: &Server, me: &User, actor: &str, host: &str, message: &Value) -> Option<Value> {
    if let Some(messages) = message.as_array() {
        let answers: Vec<Value> = messages.iter().filter_map(|message| answer(app, me, actor, host, message)).collect();
        return (!answers.is_empty()).then_some(Value::Array(answers));
    }
    let method = message["method"].as_str().unwrap_or_default();
    if method == "tools/call" {
        let id = message.get("id")?;
        let name = message["params"]["name"].as_str().unwrap_or_default();
        let args = message["params"]["arguments"].as_object().cloned().unwrap_or_default();
        // Tool errors are answers the agent can read and fix, not protocol errors.
        let (text, failed) = match call(app, me, actor, host, name, args) {
            Ok(value) => (serde_json::to_string_pretty(&value).unwrap_or_default(), false),
            Err(error) => (error.to_string(), true),
        };
        let result = json!({ "content": [{ "type": "text", "text": text }], "isError": failed });
        return Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }
    // The rest says only what the tools are, never what is in the store.
    let mut answer = agent::handle_mcp(&app.store, message)?;
    if let Some(tools) = answer["result"]["tools"].as_array_mut() {
        tools.retain(|tool| tool["name"] != LOCAL_ONLY);
    }
    Some(answer)
}

fn call(
    app: &Server,
    me: &User,
    actor: &str,
    host: &str,
    name: &str,
    args: Map<String, Value>,
) -> Result<Value, CoreError> {
    if name == LOCAL_ONLY {
        return Err(invalid(format!(
            "This server can't read files on your machine. Send the file with \
             `openboard-cli attach WEB-12 FILE`, or: curl -H \"Authorization: Bearer $TOKEN\" --data-binary @FILE \
             \"http://{host}/api/tasks/WEB-12/attachments?filename=NAME\""
        )));
    }
    // Only what MCP lists: deleting, projects, and lanes are for people, with the command.
    let tool = agent::TOOLS.iter().find(|tool| tool.name == name);
    let tool = tool.ok_or_else(|| invalid(format!("Unknown tool '{name}'.")))?;
    let required = (tool.schema)()["required"].as_array().cloned().unwrap_or_default();
    let given = |key: &str| args.get(key).is_some_and(|value| !value.is_null() && value != "");
    if let Some(missing) = required.iter().filter_map(Value::as_str).find(|key| !given(key)) {
        return Err(invalid(format!("'{missing}' is required.")));
    }
    tools::run(app, me, actor, name, args)
}
