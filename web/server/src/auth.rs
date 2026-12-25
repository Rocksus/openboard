//! Signing in: a browser trades a name and password for a cookie; tools (the command and MCP clients)
//! send a token of their own as `Authorization: Bearer`. A token can work on projects; it can't share
//! them, change accounts, or make more tokens, so a leaked one, or an agent that holds one, can't
//! spread its access.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use openboard_core::CoreError;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::accounts::{DefaultLabel, User, invalid, not_found, secret};
use crate::api::{failure, reply};
use crate::{App, blocking, tools};

const COOKIE: &str = "openboard_session";
const COOKIE_SECONDS: u32 = 180 * 24 * 60 * 60;
const WRONG_PASSWORD_DELAY: Duration = Duration::from_secs(1);
const LOGIN_LIFE: Duration = Duration::from_secs(10 * 60);
const MAX_LOGINS: usize = 100;

/// Letters and digits that can't be taken for one another.
const CODE_LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

fn cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
        .filter(|value| !value.is_empty())
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ").map(str::trim)
}

/// The name History gets for what a request does.
#[derive(Clone)]
pub struct Actor(pub String);

/// For the page's own routes: a signed-in browser. Puts the `User` into the request.
pub async fn browser(State(app): State<App>, mut request: Request, next: Next) -> Response {
    let session = cookie(request.headers()).map(str::to_string);
    match find(&app, session, true).await {
        Ok(Some(user)) => {
            request.extensions_mut().insert(user);
            next.run(request).await
        }
        Ok(None) => unauthorized("Sign in first."),
        Err(error) => failure(&error),
    }
}

/// For the routes tools use too: a token, or a signed-in browser. Puts the `User` and the `Actor` into
/// the request.
pub async fn anyone(State(app): State<App>, mut request: Request, next: Next) -> Response {
    let token = bearer(request.headers()).map(str::to_string);
    let client = token.is_some().then(|| {
        let name = request.headers().get("x-openboard-client").and_then(|name| name.to_str().ok());
        name.unwrap_or("cli").to_string()
    });
    let found = match token {
        Some(token) => find(&app, Some(token), false).await,
        None => {
            let session = cookie(request.headers()).map(str::to_string);
            find(&app, session, true).await
        }
    };
    match found {
        Ok(Some(user)) => {
            let actor = client.map_or_else(|| user.name.clone(), |client| tools::actor(&client, &user));
            request.extensions_mut().insert(Actor(actor));
            request.extensions_mut().insert(user);
            next.run(request).await
        }
        Ok(None) => unauthorized("This needs a token. Make one in Settings, or run `openboard-cli login`."),
        Err(error) => failure(&error),
    }
}

async fn find(app: &App, secret: Option<String>, session: bool) -> Result<Option<User>, CoreError> {
    let Some(secret) = secret else { return Ok(None) };
    let app = app.clone();
    blocking(move || app.accounts.find(&secret, session)).await?
}

fn unauthorized(message: &str) -> Response {
    let body = json!({ "error": { "kind": "unauthorized", "message": message } });
    (StatusCode::UNAUTHORIZED, Json(body)).into_response()
}

/// Refuses what another site's page sends, whatever cookies come along; MCP asks servers to check
/// this too. Requests without an `Origin` (the command, agents, curl) pass.
pub async fn same_origin(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let allowed = match headers.get(header::ORIGIN) {
        None => true,
        Some(origin) => origin
            .to_str()
            .ok()
            .and_then(|origin| origin.parse::<Uri>().ok())
            .and_then(|origin| origin.authority().map(|authority| authority.as_str().to_string()))
            // Behind a reverse proxy the name the browser used may only be in the forwarded header.
            .is_some_and(|origin| {
                [header::HOST.as_str(), "x-forwarded-host"]
                    .iter()
                    .filter_map(|name| headers.get(*name)?.to_str().ok())
                    .any(|host| host.eq_ignore_ascii_case(&origin))
            }),
    };
    if allowed {
        return next.run(request).await;
    }
    let message = "This request came from another site. Behind a proxy, pass the Host header on.";
    (StatusCode::FORBIDDEN, Json(json!({ "error": { "kind": "forbidden", "message": message } }))).into_response()
}

// ---- sessions ----

#[derive(Deserialize)]
pub struct Credentials {
    name: String,
    password: String,
}

pub async fn session(State(app): State<App>, headers: HeaderMap) -> Response {
    let user = match find(&app, cookie(&headers).map(str::to_string), true).await {
        Ok(user) => user,
        Err(error) => return failure(&error),
    };
    reply(blocking(move || Ok(json!({ "user": user, "setup": app.accounts.is_empty()? }))).await)
}

pub async fn set_up(State(app): State<App>, headers: HeaderMap, Json(given): Json<Credentials>) -> Response {
    let _line = app.checking.lock().await;
    let made = blocking({
        let app = app.clone();
        move || {
            let user = app.accounts.set_up(&given.name, &given.password)?;
            // Data that was here first, like a store copied from a Mac, is the admin's.
            app.reconcile()?;
            Ok(user)
        }
    });
    match made.await.and_then(|made| made) {
        Ok(user) => start_session(app.clone(), headers, user).await,
        Err(error) => failure(&error),
    }
}

pub async fn login(State(app): State<App>, headers: HeaderMap, Json(given): Json<Credentials>) -> Response {
    // One check at a time, a wrong one holding the line for a second, so guesses can't run side by side.
    let line = app.checking.lock().await;
    let found = blocking({
        let app = app.clone();
        move || app.accounts.sign_in(&given.name, &given.password)
    })
    .await
    .and_then(|found| found);
    match found {
        Ok(Some(user)) => {
            drop(line);
            start_session(app, headers, user).await
        }
        Ok(None) => {
            tokio::time::sleep(WRONG_PASSWORD_DELAY).await;
            unauthorized("That name and password don't match.")
        }
        Err(error) => failure(&error),
    }
}

async fn start_session(app: App, headers: HeaderMap, user: User) -> Response {
    let answer = Json(json!({ "ok": user }));
    match blocking(move || app.accounts.issue(&user, "Browser", true)).await.and_then(|secret| secret) {
        Ok(secret) => with_cookie(&headers, &secret, COOKIE_SECONDS, answer),
        Err(error) => failure(&error),
    }
}

/// Ends the browser's session, or the token's life for a tool that signs out.
pub async fn logout(State(app): State<App>, headers: HeaderMap) -> Response {
    let secret = bearer(&headers).or_else(|| cookie(&headers)).map(str::to_string);
    if let Some(secret) = secret
        && let Err(error) = blocking(move || app.accounts.forget(&secret)).await.and_then(|done| done)
    {
        return failure(&error);
    }
    with_cookie(&headers, "", 0, Json(json!({ "ok": null })))
}

fn with_cookie(headers: &HeaderMap, value: &str, seconds: u32, body: Json<Value>) -> Response {
    // On a home network this is often plain HTTP, where a Secure cookie would never come back.
    let https = headers.get("x-forwarded-proto").is_some_and(|proto| proto == "https");
    let secure = if https { "; Secure" } else { "" };
    let cookie = format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}");
    let mut response = body.into_response();
    if let Ok(cookie) = HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    response
}

// ---- invites ----

#[derive(Deserialize)]
pub struct Join {
    code: String,
    #[serde(default)]
    name: String,
    password: String,
}

#[derive(Deserialize)]
pub struct Code {
    code: String,
}

pub async fn invited(State(app): State<App>, Json(given): Json<Code>) -> Response {
    reply(
        blocking(move || match app.accounts.invited(&given.code)? {
            Some(user) => Ok(json!({ "name": user.map(|user| user.name) })),
            None => Err(invalid("This invite was used or has expired. Ask for a new one.")),
        })
        .await,
    )
}

pub async fn join(State(app): State<App>, headers: HeaderMap, Json(given): Json<Join>) -> Response {
    let joined = blocking({
        let app = app.clone();
        move || app.accounts.join(&given.code, &given.name, &given.password)
    });
    match joined.await.and_then(|user| user) {
        Ok(user) => start_session(app, headers, user).await,
        Err(error) => failure(&error),
    }
}

type Me = axum::Extension<User>;

pub fn admin(user: &User) -> Result<(), CoreError> {
    if user.admin { Ok(()) } else { Err(invalid("Only an admin can do this.")) }
}

pub async fn users(State(app): State<App>) -> Response {
    reply(blocking(move || app.accounts.users()).await)
}

#[derive(Deserialize)]
pub struct Invite {
    user_id: Option<String>,
}

pub async fn invite(State(app): State<App>, me: Me, Json(given): Json<Invite>) -> Response {
    reply(blocking(move || admin(&me).and_then(|()| app.accounts.invite(given.user_id.as_deref()))).await)
}

pub async fn remove_user(State(app): State<App>, me: Me, Path(id): Path<String>) -> Response {
    reply(
        blocking(move || {
            admin(&me)?;
            app.accounts.delete_user(&me, &id)?;
            app.reconcile()?;
            app.changed();
            Ok(())
        })
        .await,
    )
}

// ---- my account ----

#[derive(Deserialize)]
pub struct NewPassword {
    old: String,
    new: String,
}

pub async fn password(State(app): State<App>, me: Me, headers: HeaderMap, Json(given): Json<NewPassword>) -> Response {
    let _line = app.checking.lock().await;
    let keep = cookie(&headers).map(str::to_string);
    let changed = blocking({
        let app = app.clone();
        move || match app.accounts.sign_in(&me.name, &given.old)? {
            Some(user) => app.accounts.set_password(&user, &given.new, keep.as_deref()).map(|()| true),
            None => Ok(false),
        }
    })
    .await
    .and_then(|changed| changed);
    match changed {
        Ok(true) => Json(json!({ "ok": null })).into_response(),
        Ok(false) => {
            tokio::time::sleep(WRONG_PASSWORD_DELAY).await;
            failure(&invalid("The current password isn't right."))
        }
        Err(error) => failure(&error),
    }
}

pub async fn tokens(State(app): State<App>, me: Me) -> Response {
    reply(blocking(move || app.accounts.tokens(&me)).await)
}

#[derive(Deserialize)]
pub struct NewToken {
    name: String,
}

pub async fn new_token(State(app): State<App>, me: Me, Json(given): Json<NewToken>) -> Response {
    reply(blocking(move || app.accounts.issue(&me, &given.name, false)).await)
}

pub async fn revoke_token(State(app): State<App>, me: Me, Path(id): Path<String>) -> Response {
    reply(blocking(move || app.accounts.revoke(&me, &id)).await)
}

pub async fn default_labels(State(app): State<App>, me: Me) -> Response {
    reply(blocking(move || app.accounts.default_labels(&me)).await)
}

pub async fn set_default_labels(State(app): State<App>, me: Me, Json(labels): Json<Vec<DefaultLabel>>) -> Response {
    reply(blocking(move || app.accounts.set_default_labels(&me, &labels)).await)
}

/// Who a token belongs to, for `openboard-cli whoami`.
pub async fn whoami(me: Me) -> Response {
    Json(json!({ "ok": { "name": me.name, "admin": me.admin } })).into_response()
}

// ---- signing in from the command ----

/// `openboard-cli login`: the command asks for a code and waits; the person, signed in to the page,
/// approves it; the command gets a token. No password is typed into, or kept by, a terminal.
#[derive(Default)]
pub struct Logins(Mutex<HashMap<String, Login>>);

struct Login {
    /// What the person compares and approves.
    code: String,
    name: String,
    user: Option<User>,
    started: Instant,
}

impl Logins {
    fn open(&self) -> std::sync::MutexGuard<'_, HashMap<String, Login>> {
        let mut logins = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        logins.retain(|_, login| login.started.elapsed() < LOGIN_LIFE);
        logins
    }
}

#[derive(Deserialize)]
pub struct Start {
    name: String,
}

pub async fn start_login(State(app): State<App>, Json(given): Json<Start>) -> Response {
    let mut logins = app.logins.open();
    if logins.len() >= MAX_LOGINS {
        return failure(&invalid("Too many sign-ins are waiting. Try again in a few minutes."));
    }
    let device = secret();
    // 32 letters divide a byte evenly, so all codes are equally likely.
    let random = uuid::Uuid::new_v4().into_bytes();
    let letters: String =
        [0, 1, 2, 3, 4, 5, 10, 11].iter().map(|i| char::from(CODE_LETTERS[usize::from(random[*i] % 32)])).collect();
    let code = format!("{}-{}", &letters[..4], &letters[4..]);
    let name = given.name.chars().filter(|c| !c.is_control()).take(60).collect();
    logins.insert(device.clone(), Login { code: code.clone(), name, user: None, started: Instant::now() });
    Json(json!({ "ok": { "device": device, "code": code, "seconds": LOGIN_LIFE.as_secs() } })).into_response()
}

fn no_login() -> Response {
    failure(&invalid("No sign-in is waiting for this code. Run `openboard-cli login` again."))
}

pub async fn see_login(State(app): State<App>, Json(given): Json<Code>) -> Response {
    let logins = app.logins.open();
    match logins.values().find(|login| login.code.eq_ignore_ascii_case(given.code.trim()) && login.user.is_none()) {
        Some(login) => Json(json!({ "ok": { "name": login.name } })).into_response(),
        None => no_login(),
    }
}

pub async fn approve_login(State(app): State<App>, me: Me, Json(given): Json<Code>) -> Response {
    let mut logins = app.logins.open();
    match logins.values_mut().find(|login| login.code.eq_ignore_ascii_case(given.code.trim()) && login.user.is_none()) {
        Some(login) => {
            login.user = Some(me.0);
            Json(json!({ "ok": null })).into_response()
        }
        None => no_login(),
    }
}

#[derive(Deserialize)]
pub struct Device {
    device: String,
}

/// Null while nobody has approved; then the token, once.
pub async fn finish_login(State(app): State<App>, Json(given): Json<Device>) -> Response {
    let (name, user) = {
        let mut logins = app.logins.open();
        match logins.get(&given.device) {
            None => return failure(&not_found("this sign-in")),
            Some(Login { user: None, .. }) => return Json(json!({ "ok": null })).into_response(),
            Some(_) => {}
        }
        match logins.remove(&given.device) {
            Some(Login { name, user: Some(user), .. }) => (name, user),
            _ => return no_login(),
        }
    };
    reply(
        blocking(move || {
            let token = app.accounts.issue(&user, &name, false)?;
            Ok(json!({ "token": token, "name": user.name }))
        })
        .await,
    )
}
