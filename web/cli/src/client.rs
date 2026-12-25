//! Calls to the server.

use std::fs::File;
use std::io::Read;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;
use ureq::http::Response;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Body, ResponseExt};

use crate::login;

pub struct Client {
    pub server: String,
    token: String,
    /// Who works through this command, for History.
    actor: String,
    http: Agent,
}

fn agent() -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(120)))
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .user_agent("openboard-cli")
        .build()
        .into()
}

impl Client {
    pub fn new(server: String, token: String) -> Self {
        let actor = std::env::var("OPENBOARD_ACTOR").unwrap_or_default();
        let actor: String = actor.trim().chars().filter(|c| (' '..='~').contains(c)).collect();
        Self { server, token, actor: if actor.is_empty() { "cli".into() } else { actor }, http: agent() }
    }

    pub fn signed_in() -> Result<Self, String> {
        let (server, token) = login::saved()?;
        Ok(Self::new(server, token))
    }

    /// The server at this address, as it wants to be called: a proxy may send http on to https.
    pub fn find(address: &str) -> Result<Self, String> {
        let address = address.trim_end_matches('/');
        if !address.starts_with("http://") && !address.starts_with("https://") {
            return Err(format!("Give the whole address, like http://{address}"));
        }
        let mut client = Self::new(address.to_string(), String::new());
        let mut answer = client.http.get(format!("{address}/api/health")).call().map_err(|e| client.lost(&e))?;
        let end = answer.get_uri().to_string();
        let text = answer.body_mut().read_to_string().unwrap_or_default();
        match end.strip_suffix("/api/health") {
            Some(server) if text == "ok" => client.server = server.to_string(),
            _ => return Err(format!("There's no OpenBoard server at {address}.")),
        }
        Ok(client)
    }

    fn lost(&self, error: &ureq::Error) -> String {
        format!("Can't reach {}: {error}", self.server)
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        let request = self.http.get(format!("{}{path}", self.server)).header("authorization", self.bearer());
        unwrap(request.call().map_err(|error| self.lost(&error))?)
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let mut request = self.http.post(format!("{}{path}", self.server)).header("x-openboard-client", &self.actor);
        if !self.token.is_empty() {
            request = request.header("authorization", self.bearer());
        }
        unwrap(request.send_json(body).map_err(|error| self.lost(&error))?)
    }

    pub fn upload(&self, path: &str, file: &File) -> Result<Value, String> {
        let request = self
            .http
            .post(format!("{}{path}", self.server))
            .header("authorization", self.bearer())
            .header("x-openboard-client", &self.actor)
            .content_type("application/octet-stream");
        unwrap(request.send(file).map_err(|error| self.lost(&error))?)
    }

    pub fn download(&self, path: &str) -> Result<impl Read + use<>, String> {
        let request = self.http.get(format!("{}{path}", self.server)).header("authorization", self.bearer());
        let answer = request.call().map_err(|error| self.lost(&error))?;
        if !answer.status().is_success() {
            return Err(unwrap(answer).err().unwrap_or_else(|| "The server didn't send the file.".into()));
        }
        Ok(answer.into_body().into_reader())
    }

    /// One MCP message; `session` is the id the server gave with its answer to `initialize`.
    pub fn mcp(&self, message: &Value, session: &mut Option<String>) -> Result<Option<Value>, String> {
        let mut request = self.http.post(format!("{}/mcp", self.server)).header("authorization", self.bearer());
        if let Some(id) = session {
            request = request.header("mcp-session-id", id.as_str());
        }
        let mut answer = request.send_json(message).map_err(|error| self.lost(&error))?;
        if let Some(id) = answer.headers().get("mcp-session-id").and_then(|id| id.to_str().ok()) {
            *session = Some(id.to_string());
        }
        if answer.status() == 202 {
            return Ok(None);
        }
        if !answer.status().is_success() {
            return Err(unwrap(answer).err().unwrap_or_default());
        }
        answer.body_mut().with_config().limit(MAX_ANSWER).read_json().map(Some).map_err(|error| error.to_string())
    }
}

const MAX_ANSWER: u64 = 256 * 1024 * 1024;

/// The `ok` of an answer, or its error as text.
fn unwrap(mut answer: Response<Body>) -> Result<Value, String> {
    let status = answer.status();
    let text = answer.body_mut().with_config().limit(MAX_ANSWER).read_to_string().map_err(|error| error.to_string())?;
    let mut value: Value =
        serde_json::from_str(&text).map_err(|_| format!("The server answered {status}, not as OpenBoard does."))?;
    if status == 401 {
        return Err("Not signed in, or the token was revoked. Run `openboard-cli login URL`.".into());
    }
    match value["error"]["message"].as_str() {
        Some(message) => Err(message.to_string()),
        None => Ok(value["ok"].take()),
    }
}
