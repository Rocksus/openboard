//! OpenBoard in a browser. Without arguments this serves the Svelte app (`web/ui`), a JSON API over
//! the shared Rust core, and MCP over HTTP. With arguments it is the `openboard` command, on the same
//! store, so `docker exec openboard openboard tasks WEB` works.

mod access;
mod accounts;
mod api;
mod auth;
mod backup;
mod files;
mod mcp;
#[cfg(test)]
mod tests;
mod tools;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderValue, header};
use axum::middleware;
use axum::routing::{delete, get, post};
use openboard_core::{CoreError, NewProject, Project, ProjectStore};
use tokio::sync::watch;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

/// The largest JSON body: an export file being imported.
const MAX_JSON_BYTES: usize = 256 * 1024 * 1024;
const MAX_PUBLIC_BYTES: usize = 64 * 1024;

/// Scripts only from this server: notes are written by agents too, and nothing in them may run.
const CONTENT_POLICY: &str = "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; \
     font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; \
     frame-ancestors 'self'";

/// Store connections kept open, one per name in History.
const MAX_ACTORS: usize = 64;

pub struct Server {
    /// For reading. Writes go through `store_for`, so History says whose they are.
    store: Arc<ProjectStore>,
    store_path: String,
    accounts: accounts::Accounts,
    trace: access::Trace,
    actors: Mutex<HashMap<String, Arc<ProjectStore>>>,
    /// Held while a project is made and given its owner, so that `reconcile` can't find it between
    /// the two and give it to the admin.
    owning: Mutex<()>,
    /// One password check at a time.
    checking: tokio::sync::Mutex<()>,
    logins: auth::Logins,
    /// The store's `data_version` that pages have heard of.
    seen: Mutex<Option<i64>>,
    /// Goes up after every write, by this server or by another process on the same file.
    changes: watch::Sender<u64>,
}

type App = Arc<Server>;

impl Server {
    pub fn open(store_path: String) -> Result<App, CoreError> {
        let store = ProjectStore::open(store_path.clone())?;
        let app = Self {
            store,
            accounts: accounts::Accounts::open(Path::new(&store_path))?,
            trace: access::Trace::open(Path::new(&store_path))?,
            store_path,
            actors: Mutex::default(),
            owning: Mutex::default(),
            checking: tokio::sync::Mutex::default(),
            logins: auth::Logins::default(),
            seen: Mutex::default(),
            changes: watch::Sender::new(0),
        };
        app.reconcile()?;
        app.look_for_changes();
        Ok(Arc::new(app))
    }

    /// Tells the open pages about a write made here.
    pub fn changed(&self) {
        let mut seen = lock(&self.seen);
        if let Ok(now) = self.store.data_version() {
            *seen = Some(now);
        }
        self.changes.send_modify(|count| *count += 1);
    }

    /// Finds writes `changed` wasn't told of, by the command on this machine. Answers whether there were any.
    fn look_for_changes(&self) -> bool {
        let mut seen = lock(&self.seen);
        let Ok(now) = self.store.data_version() else { return false };
        let found = seen.replace(now).is_some_and(|before| before != now);
        if found {
            self.changes.send_modify(|count| *count += 1);
        }
        found
    }

    /// The store under a name for History. The core keeps that name per connection.
    pub fn store_for(&self, actor: &str) -> Result<Arc<ProjectStore>, CoreError> {
        let mut actors = lock(&self.actors);
        if let Some(store) = actors.get(actor) {
            return Ok(store.clone());
        }
        if actors.len() >= MAX_ACTORS {
            actors.clear();
        }
        let store = ProjectStore::open(self.store_path.clone())?;
        store.set_actor(actor);
        actors.insert(actor.to_string(), store.clone());
        Ok(store)
    }

    pub fn access<'a>(&'a self, user: &'a accounts::User) -> Result<access::Access<'a>, CoreError> {
        let memberships = self.accounts.memberships(user)?;
        Ok(access::Access { user, trace: &self.trace, store: &self.store, memberships })
    }

    /// A project of this person's, with the labels they start projects with.
    pub fn create_project(&self, user: &accounts::User, actor: &str, draft: NewProject) -> Result<Project, CoreError> {
        let _guard = self.owning();
        let store = self.store_for(actor)?;
        let project = store.create_project_from(draft)?;
        self.accounts.own(&project.id, user)?;
        for label in self.accounts.default_labels(user)? {
            store.create_label(project.id.clone(), label.name, label.color)?;
        }
        Ok(project)
    }

    pub fn owning(&self) -> MutexGuard<'_, ()> {
        lock(&self.owning)
    }

    /// Fits who has which project to the projects there are.
    pub fn reconcile(&self) -> Result<bool, CoreError> {
        let _guard = self.owning();
        self.reconcile_held()
    }

    /// For a caller that has `owning`.
    pub fn reconcile_held(&self) -> Result<bool, CoreError> {
        let projects: Vec<String> = self.store.projects(true)?.into_iter().map(|project| project.id).collect();
        self.accounts.reconcile(&projects)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn router(app: App, ui: &Path) -> Router {
    // What only a signed-in browser may do: a token can't share a project or change an account.
    let browser = Router::new()
        .route("/api/call", post(api::call))
        .route("/api/batch", post(api::batch))
        .route("/api/events", get(api::events))
        .route("/api/backups", get(backup::list).post(backup::create))
        .route("/api/projects/{project}/members", get(api::members).post(api::share))
        .route("/api/projects/{project}/members/{name}", delete(api::unshare))
        .route("/api/users", get(auth::users))
        .route("/api/users/{id}", delete(auth::remove_user))
        .route("/api/invites", post(auth::invite))
        .route("/api/me/password", post(auth::password))
        .route("/api/me/labels", get(auth::default_labels).put(auth::set_default_labels))
        .route("/api/me/tokens", get(auth::tokens).post(auth::new_token))
        .route("/api/me/tokens/{id}", delete(auth::revoke_token))
        .route("/api/cli/see", post(auth::see_login))
        .route("/api/cli/approve", post(auth::approve_login))
        .layer(middleware::from_fn_with_state(app.clone(), auth::browser));
    let anyone = Router::new()
        .route("/api/tool", post(tools::call))
        .route("/api/whoami", get(auth::whoami))
        .route("/api/export", get(files::export))
        .route("/api/tasks/{task}/attachments", post(files::upload).layer(DefaultBodyLimit::disable()))
        .route("/api/tasks/{task}/attachments/{id}", get(files::download))
        .route("/mcp", post(mcp::post).delete(mcp::end))
        .layer(middleware::from_fn_with_state(app.clone(), auth::anyone));
    // Before signing in, small requests are all there is.
    let public = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/session", get(auth::session))
        .route("/api/setup", post(auth::set_up))
        .route("/api/login", post(auth::login))
        .route("/api/logout", post(auth::logout))
        .route("/api/invited", post(auth::invited))
        .route("/api/join", post(auth::join))
        .route("/api/cli/start", post(auth::start_login))
        .route("/api/cli/finish", post(auth::finish_login))
        .route("/api/{*rest}", axum::routing::any(|| async { axum::http::StatusCode::NOT_FOUND }))
        .layer(DefaultBodyLimit::max(MAX_PUBLIC_BYTES));

    // Built files carry a hash in their name, so they never change; the page that names them does.
    let assets = Router::new()
        .fallback_service(ServeDir::new(ui.join("assets")))
        .layer(header_layer(header::CACHE_CONTROL, "public, max-age=31536000, immutable"));
    let pages = Router::new()
        .fallback_service(ServeDir::new(ui).fallback(ServeFile::new(ui.join("index.html"))))
        .layer(header_layer(header::CACHE_CONTROL, "no-cache"))
        .layer(header_layer(header::CONTENT_SECURITY_POLICY, CONTENT_POLICY));

    Router::new()
        .merge(browser)
        .merge(anyone)
        .merge(public)
        .nest("/assets", assets)
        .fallback_service(pages)
        .layer(middleware::from_fn(auth::same_origin))
        .layer(DefaultBodyLimit::max(MAX_JSON_BYTES))
        .layer(CompressionLayer::new())
        .layer(header_layer(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header_layer(header::REFERRER_POLICY, "same-origin"))
        .with_state(app)
}

fn header_layer(name: header::HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}

/// Runs store work off the async threads: every call takes the store's lock and may touch the disk.
pub async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, CoreError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| CoreError::Storage { message: "The server failed on this request.".into() })
}

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if !arguments.is_empty() {
        std::process::exit(openboard_core::run_command_line(arguments));
    }
    if let Err(message) = serve() {
        eprintln!("openboard: {message}");
        std::process::exit(1);
    }
}

#[tokio::main]
async fn serve() -> Result<(), String> {
    let store_path = setting("OPENBOARD_STORE").unwrap_or_else(openboard_core::cli::default_store);
    let address: SocketAddr = setting("OPENBOARD_LISTEN")
        .unwrap_or_else(|| "127.0.0.1:8080".into())
        .parse()
        .map_err(|_| "OPENBOARD_LISTEN is an address and port, like 0.0.0.0:8080.".to_string())?;
    let ui = setting("OPENBOARD_UI")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/dist"));
    if !ui.join("index.html").is_file() {
        return Err(format!("No built app at {}. Run `npm run build` in web/ui, or set OPENBOARD_UI.", ui.display()));
    }
    let app = Server::open(store_path.clone()).map_err(|error| format!("Can't open {store_path}: {error}"))?;
    if app.accounts.is_empty().map_err(|error| error.to_string())? {
        eprintln!("openboard: no accounts yet. Open the page now: whoever opens it first becomes the admin.");
    }
    tokio::spawn(watch_other_writers(app.clone()));
    if setting("OPENBOARD_BACKUPS").as_deref() != Some("off") {
        tokio::spawn(backup::daily(app.clone()));
    }
    let listener =
        tokio::net::TcpListener::bind(address).await.map_err(|error| format!("Can't listen on {address}: {error}"))?;
    println!("openboard: http://{address}, data in {store_path}");
    tokio::select! {
        result = async { axum::serve(listener, router(app, &ui)).await } => result.map_err(|error| error.to_string()),
        // No draining: event streams never end by themselves, and SQLite commits or rolls back whole.
        () = stop_signal() => Ok(()),
    }
}

/// The command on this machine writes through its own connection; the apps' one-second check finds that.
async fn watch_other_writers(app: App) {
    let mut every = tokio::time::interval(Duration::from_secs(1));
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        every.tick().await;
        let app = app.clone();
        let looked = blocking(move || {
            // It may have made a project, which then needs an owner.
            if app.look_for_changes() && app.reconcile()? {
                app.changed();
            }
            Ok::<_, CoreError>(())
        });
        if let Err(error) = looked.await.and_then(|looked| looked) {
            eprintln!("openboard: {error}");
        }
    }
}

async fn stop_signal() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    {
        let Ok(mut terminate) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) else {
            return interrupt.await;
        };
        tokio::select! {
            () = interrupt => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    interrupt.await;
}
