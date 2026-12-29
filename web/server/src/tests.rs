use std::path::PathBuf;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{App, Server, backup, router};

const PASSWORD: &str = "correct horse";

/// A server on a store in its own temporary folder, deleted with it.
struct Site {
    folder: PathBuf,
    app: App,
    router: Router,
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn site() -> Site {
    let folder = std::env::temp_dir().join(format!("openboard-web-{}", uuid::Uuid::new_v4()));
    let ui = folder.join("ui");
    std::fs::create_dir_all(ui.join("assets")).unwrap();
    std::fs::write(ui.join("index.html"), "<title>OpenBoard</title>").unwrap();
    std::fs::write(ui.join("assets/app-1.js"), "1").unwrap();
    let app = Server::open(folder.join("OpenBoard.sqlite").to_string_lossy().into_owned()).unwrap();
    Site { router: router(app.clone(), &ui), app, folder }
}

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&self.body)))
    }

    fn cookie(&self) -> String {
        self.headers[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_string()
    }
}

impl Site {
    async fn send(&self, method: &str, path: &str, headers: &[(&str, &str)], body: impl Into<Body>) -> Answer {
        let mut request = Request::builder().method(method).uri(path).header(header::HOST, "board.home");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = self.router.clone().oneshot(request.body(body.into()).unwrap()).await.unwrap();
        let (parts, body) = response.into_parts();
        let body = body.collect().await.unwrap().to_bytes().to_vec();
        Answer { status: parts.status, headers: parts.headers, body }
    }

    async fn post(&self, path: &str, headers: &[(&str, &str)], body: Value) -> Answer {
        let headers = [&[("content-type", "application/json")], headers].concat();
        self.send("POST", path, &headers, body.to_string()).await
    }

    /// The first account, `sam`, who is the admin.
    async fn admin(&self) -> Person<'_> {
        let made = self.post("/api/setup", &[], json!({ "name": "Sam", "password": PASSWORD })).await;
        assert_eq!(made.status, StatusCode::OK, "{}", made.json());
        self.person(made.cookie()).await
    }

    async fn person(&self, cookie: String) -> Person<'_> {
        let mut person = Person { site: self, cookie, token: String::new() };
        person.token = person.post("/api/me/tokens", json!({ "name": "laptop" })).await["ok"].as_str().unwrap().into();
        person
    }

    /// Someone the admin invited.
    async fn invited(&self, admin: &Person<'_>, name: &str) -> Person<'_> {
        let code = admin.post("/api/invites", json!({})).await["ok"].clone();
        let joined = self.post("/api/join", &[], json!({ "code": code, "name": name, "password": PASSWORD })).await;
        assert_eq!(joined.status, StatusCode::OK, "{}", joined.json());
        self.person(joined.cookie()).await
    }
}

/// Someone signed in, with a token for their tools.
struct Person<'a> {
    site: &'a Site,
    cookie: String,
    token: String,
}

/// A project with one task in To Do.
struct Board {
    id: Value,
    lanes: Vec<Value>,
    task: Value,
}

impl Person<'_> {
    async fn post(&self, path: &str, body: Value) -> Value {
        self.site.post(path, &[("cookie", &self.cookie)], body).await.json()
    }

    async fn get(&self, path: &str) -> Answer {
        self.site.send("GET", path, &[("cookie", &self.cookie)], "").await
    }

    async fn call(&self, method: &str, args: Value) -> Value {
        self.post("/api/call", json!({ "method": method, "args": args })).await
    }

    async fn ok(&self, method: &str, args: Value) -> Value {
        let answer = self.call(method, args).await;
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        answer["ok"].clone()
    }

    async fn tool(&self, tool: &str, args: Value) -> Value {
        let bearer = format!("Bearer {}", self.token);
        let call = json!({ "tool": tool, "args": args });
        self.site.post("/api/tool", &[("authorization", &bearer)], call).await.json()
    }

    async fn tool_ok(&self, tool: &str, args: Value) -> Value {
        let answer = self.tool(tool, args).await;
        assert!(answer.get("error").is_none(), "{tool}: {answer}");
        answer["ok"].clone()
    }

    async fn project(&self, name: &str, key: &str) -> Value {
        let draft = json!({
            "name": name, "key": key, "icon": "", "color": "", "theme_colors": [],
            "theme_mode": "auto", "theme_intensity": 50, "theme_grain": 0,
        });
        self.ok("create_project_from", json!({ "draft": draft })).await
    }

    async fn board(&self, name: &str, key: &str) -> Board {
        let project = self.project(name, key).await;
        let lanes = self.ok("lanes", json!({ "project_id": project["id"] })).await;
        let lanes = lanes.as_array().unwrap().clone();
        let task = self
            .ok("create_task", json!({ "lane_id": lanes[1]["id"], "title": format!("{key} task"), "at_top": false }))
            .await;
        Board { id: project["id"].clone(), lanes, task }
    }

    async fn share(&self, board: &Board, name: &str, owner: bool) -> Value {
        let path = format!("/api/projects/{}/members", board.id.as_str().unwrap());
        self.post(&path, json!({ "name": name, "owner": owner })).await
    }

    async fn unshare(&self, board: &Board, name: &str) -> Value {
        let path = format!("/api/projects/{}/members/{name}", board.id.as_str().unwrap());
        self.site.send("DELETE", &path, &[("cookie", &self.cookie)], "").await.json()
    }

    async fn keys(&self) -> Vec<String> {
        let projects = self.ok("projects", json!({})).await;
        projects.as_array().unwrap().iter().map(|project| project["key"].as_str().unwrap().to_string()).collect()
    }
}

fn refused(answer: &Value) -> bool {
    answer.get("ok").is_none() && answer.get("error").is_some()
}

/// Refused for whose it is, not for a mistake in the call.
fn kept_out(answer: &Value) -> bool {
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    refused(answer)
        && answer["error"]["kind"] != "bad_call"
        && !message.contains("required")
        && !message.contains("available")
        && !message.contains("Unknown")
}

#[tokio::test]
async fn store_calls_work_and_announce_changes_once() {
    let site = site();
    let sam = site.admin().await;
    let changes = site.app.changes.subscribe();
    let Board { id, lanes, task } = sam.board("Website", "WEB").await;
    let after_writes = *changes.borrow();
    assert_eq!(after_writes, 2);
    assert!(!site.app.look_for_changes(), "its own writes aren't news");

    let reads = json!([
        { "method": "tasks", "args": { "project_id": id } },
        { "method": "projects", "args": {} },
    ]);
    let answers = sam.post("/api/batch", reads).await["ok"].clone();
    assert_eq!(answers[0]["ok"][0]["title"], "WEB task");
    assert_eq!((&answers[1]["ok"][0]["key"], &answers[1]["ok"][0]["owner"]), (&json!("WEB"), &json!(true)));
    let writes = json!([{ "method": "delete_task", "args": { "id": task["id"] } }]);
    assert!(refused(&sam.post("/api/batch", writes).await));
    assert_eq!(*changes.borrow(), after_writes, "reads announce nothing");

    let row = json!({ "by": "priority", "priority": "high" });
    let args = json!({ "id": task["id"], "lane_id": lanes[2]["id"], "index": 0, "row": row });
    let moved = sam.ok("move_task_to_swimlane", args).await;
    assert_eq!((&moved["priority"], &moved["status"]), (&json!("high"), &json!("doing")));
    assert_eq!(sam.ok("task", json!({ "id": task["id"] })).await["priority"], "high");
    assert!(sam.ok("task", json!({ "id": "gone" })).await.is_null());

    let module = sam.ok("create_module", json!({ "project_id": id, "name": "Launch", "description": "" })).await;
    let module = sam.ok("set_module_archived", json!({ "id": module["id"], "archived": true })).await;
    assert_eq!(module["archived"], true);

    let history = sam.ok("task_history", json!({ "task_id": task["id"] })).await;
    assert!(history.as_array().unwrap().iter().all(|change| change["actor"] == "sam"), "{history}");

    sam.ok("delete_project", json!({ "id": id })).await;
    assert!(sam.keys().await.is_empty());
}

#[tokio::test]
async fn methods_nobody_may_call_are_refused() {
    let site = site();
    let sam = site.admin().await;
    let board = sam.board("Website", "WEB").await;
    for (method, args) in [
        ("add_attachment", json!({ "task_id": board.task["id"], "source_path": "/etc/passwd" })),
        ("export_bundle", json!({ "destination": "/tmp/x" })),
        ("import_bundle", json!({ "source": "/tmp/x", "mode": "replace" })),
        ("export_json", json!({})),
        ("attachment_path", json!({ "id": "x" })),
        ("no_such_method", json!({})),
        // These would answer for every project.
        ("item_links", json!({ "task_id": null })),
        ("blocked_task_ids", json!({ "project_id": null })),
        ("outside_links", json!({ "task_id": null, "connector": null })),
    ] {
        assert!(refused(&sam.call(method, args).await), "{method}");
    }
    for tool in ["add_attachment", "export_data", "import_data", "discard_changes", "connect_task", "connector_state"] {
        assert!(refused(&sam.tool(tool, json!({ "id": "WEB-1", "path": "/etc/passwd" })).await), "{tool}");
    }
}

#[tokio::test]
async fn the_first_person_sets_up_and_the_rest_are_invited() {
    let site = site();
    let session = site.send("GET", "/api/session", &[], "").await.json();
    assert_eq!(session["ok"], json!({ "user": null, "setup": true }));
    let short = site.post("/api/setup", &[], json!({ "name": "sam", "password": "short" })).await;
    assert_eq!(short.status, StatusCode::BAD_REQUEST);
    let sam = site.admin().await;
    let again = site.post("/api/setup", &[], json!({ "name": "eve", "password": PASSWORD })).await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST);

    let code = sam.post("/api/invites", json!({})).await["ok"].clone();
    assert_eq!(site.post("/api/invited", &[], json!({ "code": code })).await.json()["ok"], json!({ "name": null }));
    let join = |name: &str| json!({ "code": code, "name": name, "password": PASSWORD });
    assert_eq!(site.post("/api/join", &[], join("a b")).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(site.post("/api/join", &[], join("sam")).await.status, StatusCode::BAD_REQUEST, "taken");
    let joined = site.post("/api/join", &[], join("ana")).await;
    assert_eq!(joined.json()["ok"]["admin"], false);
    assert_eq!(site.post("/api/join", &[], join("eve")).await.status, StatusCode::BAD_REQUEST, "used");

    let ana = site.person(joined.cookie()).await;
    assert!(refused(&ana.post("/api/invites", json!({})).await));
    let users = ana.get("/api/users").await.json()["ok"].clone();
    let ray_id = users[1]["id"].as_str().unwrap();
    let remove = site.send("DELETE", &format!("/api/users/{ray_id}"), &[("cookie", &ana.cookie)], "").await;
    assert!(refused(&remove.json()));

    // The same invite for someone who forgot their password: old sessions end.
    let code = sam.post("/api/invites", json!({ "user_id": users[0]["id"] })).await["ok"].clone();
    assert_eq!(site.post("/api/invited", &[], json!({ "code": code })).await.json()["ok"]["name"], "ana");
    let reset = json!({ "code": code, "password": "a new password" });
    assert_eq!(site.post("/api/join", &[], reset).await.status, StatusCode::OK);
    assert_eq!(ana.get("/api/users").await.status, StatusCode::UNAUTHORIZED);

    // Removing someone hands what only they owned to the admin.
    let login = site.post("/api/login", &[], json!({ "name": "ANA", "password": "a new password" })).await;
    let ana = site.person(login.cookie()).await;
    ana.board("Garden", "GAR").await;
    assert!(sam.keys().await.is_empty());
    let path = format!("/api/users/{}", users[0]["id"].as_str().unwrap());
    assert_eq!(site.send("DELETE", &path, &[("cookie", &sam.cookie)], "").await.status, StatusCode::OK);
    assert_eq!(sam.keys().await, ["GAR"]);
    assert!(refused(&ana.tool("list_projects", json!({})).await));
}

#[tokio::test]
async fn signing_in_guards_everything_but_the_page() {
    let site = site();
    let sam = site.admin().await;
    let projects = json!({ "method": "projects", "args": {} });
    for path in ["/api/call", "/api/tool", "/mcp", "/api/me/tokens", "/api/invites", "/api/cli/approve"] {
        assert_eq!(site.post(path, &[], projects.clone()).await.status, StatusCode::UNAUTHORIZED, "{path}");
    }
    for path in ["/api/export", "/api/events", "/api/backups", "/api/users", "/api/tasks/x/attachments/y"] {
        assert_eq!(site.send("GET", path, &[], "").await.status, StatusCode::UNAUTHORIZED, "{path}");
    }
    assert_eq!(site.send("GET", "/", &[], "").await.status, StatusCode::OK);

    for (name, password) in [("sam", "guess guess"), ("nobody", PASSWORD)] {
        let wrong = site.post("/api/login", &[], json!({ "name": name, "password": password })).await;
        assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
        assert!(wrong.headers.get(header::SET_COOKIE).is_none());
    }
    let right = site.post("/api/login", &[], json!({ "name": "sam", "password": PASSWORD })).await;
    let cookie = right.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax") && !cookie.contains("Secure"));
    let pair = right.cookie();
    assert_eq!(site.post("/api/call", &[("cookie", &pair)], projects.clone()).await.status, StatusCode::OK);

    // A token is for tools: it can't be a session, make tokens, or share. A session isn't a token.
    let bearer = format!("Bearer {}", sam.token);
    let as_cookie = format!("openboard_session={}", sam.token);
    let as_token = format!("Bearer {}", pair.split_once('=').unwrap().1);
    for headers in [("authorization", bearer.as_str()), ("cookie", as_cookie.as_str())] {
        assert_eq!(site.post("/api/me/tokens", &[headers], json!({ "name": "x" })).await.status, 401);
        assert_eq!(site.post("/api/projects/x/members", &[headers], json!({})).await.status, 401);
    }
    assert_eq!(site.send("GET", "/api/whoami", &[("authorization", &as_token)], "").await.status, 401);
    assert_eq!(site.send("GET", "/api/whoami", &[("authorization", &bearer)], "").await.json()["ok"]["name"], "sam");

    // A new password ends the other sessions and keeps the tokens.
    let change = json!({ "old": PASSWORD, "new": "another password" });
    assert!(refused(&sam.post("/api/me/password", json!({ "old": "wrong", "new": "another password" })).await));
    assert!(!refused(&sam.post("/api/me/password", change).await));
    assert_eq!(site.post("/api/call", &[("cookie", &pair)], projects).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(sam.get("/api/users").await.status, StatusCode::OK);
    assert!(!refused(&sam.tool("list_projects", json!({})).await));

    // Revoked, and signed out.
    let tokens = sam.get("/api/me/tokens").await.json()["ok"].clone();
    assert!(!tokens.to_string().contains(&sam.token), "secrets are shown once");
    let path = format!("/api/me/tokens/{}", tokens[0]["id"].as_str().unwrap());
    assert_eq!(site.send("DELETE", &path, &[("cookie", &sam.cookie)], "").await.status, StatusCode::OK);
    assert!(refused(&sam.tool("list_projects", json!({})).await));
    sam.post("/api/logout", json!({})).await;
    assert_eq!(sam.get("/api/users").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn accounts_survive_a_restart() {
    let site = site();
    let sam = site.admin().await;
    sam.board("Website", "WEB").await;
    let app = Server::open(site.app.store_path.clone()).unwrap();
    let request = Request::get("/api/users").header("cookie", &sam.cookie).body(Body::empty()).unwrap();
    let response = router(app, &site.folder.join("ui")).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn nobody_reaches_a_project_that_isnt_shared_with_them() {
    let site = site();
    let sam = site.admin().await;
    let ana = site.invited(&sam, "ana").await;
    let theirs = sam.board("Website", "WEB").await;
    let mine = ana.board("Garden", "GAR").await;
    // One of everything in the project that isn't Ana's.
    let (project, task, lane) = (&theirs.id, &theirs.task["id"], &theirs.lanes[1]["id"]);
    let label = sam.ok("create_label", json!({ "project_id": project, "name": "Secret", "color": "red" })).await;
    let module = sam.ok("create_module", json!({ "project_id": project, "name": "Hidden", "description": "" })).await;
    let pin = sam.ok("pin_item", json!({ "kind": "task", "item_id": task })).await;
    let link =
        json!({ "source_item": task, "kind": "evidence", "target_item": null, "target_ref": "https://a.example" });
    sam.ok("create_item_link", link).await;
    let link = sam.ok("item_links", json!({ "task_id": task })).await[0].clone();
    sam.ok("move_task", json!({ "id": task, "lane_id": theirs.lanes[2]["id"], "index": 0 })).await;
    let upload = format!("/api/tasks/{}/attachments?filename=a.txt", task.as_str().unwrap());
    let file = site.send("POST", &upload, &[("cookie", &sam.cookie)], "secret").await.json()["ok"].clone();
    let entry = sam.ok("add_log_entry", json!({ "task_id": task, "text": "Secret plan" })).await;
    let upload_to_log = format!("{upload}&log={}", entry["id"].as_str().unwrap());
    let changes = sam.tool_ok("get_history", json!({ "id": "WEB-1" })).await["history"].clone();
    let change = &changes[0]["change"];
    let before = sam.get("/api/export").await.body;

    let mut edited = theirs.task.clone();
    edited["title"] = json!("Taken");
    let mut mine_edited = mine.task.clone();
    mine_edited["module_id"] = module["id"].clone();
    let settings = json!({ "project": sam.ok("projects", json!({})).await[0], "labels": [], "new_label_name": "",
        "new_label_color": "blue", "repository": null });
    let calls = [
        ("archived_tasks", json!({ "project_id": project })),
        ("attachments", json!({ "task_id": task })),
        ("blocked_task_ids", json!({ "project_id": project })),
        ("commit_details", json!({ "project_id": project, "id": "abc1234" })),
        ("item_links", json!({ "task_id": task })),
        ("labels", json!({ "project_id": project })),
        ("lanes", json!({ "project_id": project })),
        ("modules", json!({ "project_id": project })),
        ("outside_links", json!({ "task_id": task, "connector": null })),
        ("pins", json!({ "project_id": project })),
        ("project_repository", json!({ "project_id": project })),
        ("task_history", json!({ "task_id": task })),
        ("task_log", json!({ "task_id": task })),
        ("add_log_entry", json!({ "task_id": task, "text": "x" })),
        ("delete_log_entry", json!({ "id": entry["id"] })),
        ("tasks", json!({ "project_id": project })),
        ("archive_task", json!({ "id": task })),
        ("restore_task", json!({ "id": task })),
        ("release_task", json!({ "id": task })),
        ("delete_task", json!({ "id": task })),
        ("update_task_from", json!({ "base": theirs.task, "task": edited })),
        ("set_task_commit", json!({ "task": theirs.task, "id": "" })),
        ("set_task_labels", json!({ "task_id": task, "label_ids": [] })),
        ("create_task", json!({ "lane_id": lane, "title": "x", "at_top": true })),
        ("move_task", json!({ "id": task, "lane_id": lane, "index": 0 })),
        ("move_task_to_swimlane", json!({ "id": task, "lane_id": lane, "index": 0, "row": null })),
        ("create_lane", json!({ "project_id": project, "name": "x", "status": "todo" })),
        ("rename_lane", json!({ "id": lane, "name": "x" })),
        ("set_lane_status", json!({ "id": lane, "status": "done" })),
        ("move_lane", json!({ "id": lane, "index": 2 })),
        ("delete_lane", json!({ "id": lane, "move_tasks_to": theirs.lanes[2]["id"] })),
        ("create_label", json!({ "project_id": project, "name": "x", "color": "red" })),
        ("update_label", json!({ "label": label })),
        ("delete_label", json!({ "id": label["id"] })),
        ("create_module", json!({ "project_id": project, "name": "x", "description": "" })),
        ("update_module", json!({ "module": module })),
        ("set_module_archived", json!({ "id": module["id"], "archived": true })),
        ("delete_module", json!({ "id": module["id"] })),
        ("pin_item", json!({ "kind": "module", "item_id": module["id"] })),
        ("unpin_item", json!({ "kind": "task", "item_id": task })),
        ("move_pin", json!({ "id": pin["id"], "index": 0 })),
        ("remove_attachment", json!({ "id": file["id"] })),
        ("delete_item_link", json!({ "id": link["id"] })),
        ("restore_change", json!({ "change": change })),
        ("restore_change", json!({ "change": "e1" })),
        ("import_external", json!({ "project_id": project, "content": "[]" })),
        ("move_project", json!({ "id": project, "index": 0 })),
        ("set_project_archived", json!({ "id": project, "archived": true })),
        ("delete_project", json!({ "id": project })),
        ("save_project_settings", settings),
        ("import_json", json!({ "json": String::from_utf8(before.clone()).unwrap(), "mode": "merge" })),
        // Across, from a project of Ana's.
        ("move_task", json!({ "id": mine.task["id"], "lane_id": lane, "index": 0 })),
        ("move_task_to_swimlane", json!({ "id": mine.task["id"], "lane_id": lane, "index": 0, "row": null })),
        ("set_task_labels", json!({ "task_id": mine.task["id"], "label_ids": [label["id"]] })),
        ("update_task_from", json!({ "base": mine.task, "task": mine_edited })),
        ("delete_lane", json!({ "id": mine.lanes[1]["id"], "move_tasks_to": lane })),
        (
            "create_item_link",
            json!({ "source_item": mine.task["id"], "kind": "blocks", "target_item": task, "target_ref": null }),
        ),
        (
            "create_item_link",
            json!({ "source_item": task, "kind": "blocks", "target_item": mine.task["id"], "target_ref": null }),
        ),
    ];
    for (method, args) in calls {
        let answer = ana.call(method, args.clone()).await;
        assert!(kept_out(&answer), "{method} {args}: {answer}");
        let text = answer.to_string();
        assert!(!text.contains("Website") && !text.contains("Secret") && !text.contains("Hidden"), "{method}: {text}");
    }
    assert!(ana.ok("task", json!({ "id": task })).await.is_null());
    assert_eq!(ana.keys().await, ["GAR"]);
    for query in ["WEB", "Website", "Hidden", "Secret", "task"] {
        let found = ana.ok("search", json!({ "query": query, "limit": 20 })).await.to_string();
        assert!(!found.contains("WEB") && !found.contains("Hidden") && !found.contains("Website"), "{query}: {found}");
    }

    // The same with the tools.
    for (tool, args) in [
        ("list_tasks", json!({ "project": "WEB" })),
        ("list_tasks", json!({ "project": "website" })),
        ("next_task", json!({ "project": "WEB" })),
        ("get_task", json!({ "id": "WEB-1" })),
        ("get_history", json!({ "id": "WEB-1" })),
        ("get_history", json!({ "id": "WEB" })),
        ("restore_change", json!({ "change": change })),
        ("create_task", json!({ "project": "WEB", "title": "x" })),
        ("create_tasks", json!({ "project": "WEB", "tasks": [{ "title": "x" }] })),
        ("create_label", json!({ "project": "WEB", "name": "x" })),
        ("create_module", json!({ "project": "WEB", "name": "x" })),
        ("create_lane", json!({ "project": "WEB", "name": "x", "status": "todo" })),
        ("update_lane", json!({ "project": "WEB", "lane": "To Do", "name": "x" })),
        ("update_label", json!({ "project": "WEB", "label": "Secret", "name": "x" })),
        ("update_module", json!({ "project": "WEB", "module": "Hidden", "name": "x" })),
        ("update_project", json!({ "project": "WEB", "name": "x" })),
        ("set_project_repository", json!({ "project": "WEB", "path": "/tmp" })),
        ("import_file", json!({ "project": "WEB", "content": "[]" })),
        ("update_task", json!({ "id": "WEB-1", "title": "x" })),
        ("claim_task", json!({ "id": "WEB-1", "agent": "claude" })),
        ("release_task", json!({ "id": "WEB-1" })),
        ("archive_task", json!({ "id": "WEB-1" })),
        ("restore_task", json!({ "id": "WEB-1" })),
        ("delete_task", json!({ "id": "WEB-1" })),
        ("link_task", json!({ "id": "GAR-1", "kind": "blocks", "target": "WEB-1" })),
        ("link_task", json!({ "id": "GAR-1", "kind": " Relates ", "target": "WEB-1" })),
        ("link_task", json!({ "id": "WEB-1", "kind": "blocks", "target": "GAR-1" })),
        ("unlink_task", json!({ "id": "WEB-1", "link_id": link["id"] })),
        ("unlink_task", json!({ "id": "GAR-1", "link_id": link["id"] })),
        ("add_log", json!({ "id": "WEB-1", "text": "x" })),
        ("get_log", json!({ "id": "WEB-1" })),
        ("list_attachments", json!({ "id": "WEB-1" })),
        ("remove_attachment", json!({ "id": "WEB-1", "attachment_id": file["id"] })),
        ("remove_attachment", json!({ "id": "GAR-1", "attachment_id": file["id"] })),
    ] {
        let answer = ana.tool(tool, args.clone()).await;
        assert!(kept_out(&answer), "{tool} {args}: {answer}");
        let text = answer.to_string();
        assert!(!text.contains("Website") && !text.contains("Secret") && !text.contains("Hidden"), "{tool}: {text}");
    }
    assert_eq!(ana.tool_ok("list_projects", json!({})).await.as_array().unwrap().len(), 1);
    assert_eq!(ana.tool_ok("next_task", json!({})).await["id"], "GAR-1");
    let found = ana.tool_ok("search_tasks", json!({ "query": "task" })).await;
    assert_eq!((found.as_array().unwrap().len(), &found[0]["id"]), (1, &json!("GAR-1")));

    // Files and people.
    let id = theirs.id.as_str().unwrap();
    let download =
        |task: &Value| format!("/api/tasks/{}/attachments/{}", task.as_str().unwrap(), file["id"].as_str().unwrap());
    for path in [
        download(task),
        download(&json!("WEB-1")),
        download(&mine.task["id"]),
        format!("/api/export?project={id}"),
        "/api/export?project=WEB".into(),
        "/api/export".into(),
        "/api/backups".into(),
        format!("/api/projects/{id}/members"),
    ] {
        assert!(refused(&ana.get(&path).await.json()), "{path}");
    }
    let mine_with_their_entry = upload_to_log.replace(task.as_str().unwrap(), mine.task["id"].as_str().unwrap());
    for path in [&upload, &upload_to_log, &mine_with_their_entry] {
        assert!(refused(&site.send("POST", path, &[("cookie", &ana.cookie)], "x").await.json()), "{path}");
    }
    assert!(refused(&ana.share(&theirs, "ana", true).await));
    assert!(refused(&ana.unshare(&theirs, "ana").await));
    assert!(refused(&ana.unshare(&theirs, "sam").await));

    let after = sam.get("/api/export").await.body;
    let tidy = |bytes: Vec<u8>| {
        let mut value: Value = serde_json::from_slice(&bytes).unwrap();
        value.as_object_mut().unwrap().remove("exported_at");
        value
    };
    assert_eq!(tidy(before), tidy(after), "nothing of either changed");
}

#[tokio::test]
async fn owners_share_and_members_work_but_dont_run_the_project() {
    let site = site();
    let sam = site.admin().await;
    let ana = site.invited(&sam, "ana").await;
    let ben = site.invited(&sam, "ben").await;
    // Ana isn't an admin, so what she may do here comes from owning the project.
    let board = ana.board("Garden", "GAR").await;
    assert!(sam.keys().await.is_empty(), "an admin sees only what is shared with them");
    assert!(refused(&ana.share(&board, "nobody", false).await));
    let members = ana.share(&board, "Ben", false).await["ok"].clone();
    assert_eq!(members, json!([{ "name": "ana", "owner": true }, { "name": "ben", "owner": false }]));

    let shared = ben.ok("projects", json!({})).await[0].clone();
    assert_eq!((&shared["owner"], &shared["people"]), (&json!(false), &json!(2)));
    ben.ok("move_task", json!({ "id": board.task["id"], "lane_id": board.lanes[2]["id"], "index": 0 })).await;
    ben.ok("create_label", json!({ "project_id": board.id, "name": "Seeds", "color": "green" })).await;
    ben.ok("create_lane", json!({ "project_id": board.id, "name": "Review", "status": "doing" })).await;
    ben.tool_ok("update_task", json!({ "id": "gar-1", "title": "Dig", "add_labels": ["seeds"] })).await;
    let history = ana.tool_ok("get_history", json!({ "id": "GAR-1" })).await["history"].clone();
    let actors: Vec<&str> = history.as_array().unwrap().iter().filter_map(|change| change["actor"].as_str()).collect();
    assert!(actors.contains(&"ben") && actors.contains(&"cli (ben)"), "{actors:?}");

    let settings = |project: &Value, repository: Value| json!({ "project": project, "labels": [], "new_label_name": "", "new_label_color": "blue", "repository": repository });
    for (method, args) in [
        ("delete_project", json!({ "id": board.id })),
        ("set_project_archived", json!({ "id": board.id, "archived": true })),
        ("save_project_settings", settings(&shared, Value::Null)),
    ] {
        assert!(refused(&ben.call(method, args).await), "{method}");
    }
    assert!(refused(&ben.tool("update_project", json!({ "project": "GAR", "name": "x" })).await));
    assert!(refused(&ben.share(&board, "sam", false).await));
    assert!(refused(&ben.unshare(&board, "ana").await));
    ana.ok("save_project_settings", settings(&shared, Value::Null)).await;
    // A path is the server's, so it is its admin's to give.
    assert!(refused(&ana.call("save_project_settings", settings(&shared, json!("/tmp"))).await));
    assert!(refused(&ana.tool("set_project_repository", json!({ "project": "GAR", "path": "/tmp" })).await));

    // A link into a project the other person doesn't have isn't shown. History still says that one
    // was made, with the id the maker gave (`relates PRI-1`), but nothing of what is there.
    ben.board("Private", "PRI").await;
    ben.tool_ok("link_task", json!({ "id": "GAR-1", "kind": "relates", "target": "PRI-1" })).await;
    assert_eq!(ben.tool_ok("get_task", json!({ "id": "GAR-1" })).await["links"].as_array().unwrap().len(), 1);
    let seen = ana.tool_ok("get_task", json!({ "id": "GAR-1" })).await;
    assert!(seen["links"].as_array().unwrap().is_empty() && !seen.to_string().contains("PRI task"), "{seen}");

    // There is always an owner; a member can leave; leaving ends the reach at once.
    assert!(refused(&ana.unshare(&board, "ana").await));
    assert!(refused(&ana.share(&board, "ana", false).await));
    assert!(!refused(&ben.unshare(&board, "ben").await));
    assert_eq!(ben.keys().await, ["PRI"]);
    assert!(refused(&ben.tool("get_task", json!({ "id": "GAR-1" })).await));
}

#[tokio::test]
async fn each_person_has_their_own_order() {
    let site = site();
    let sam = site.admin().await;
    let ana = site.invited(&sam, "ana").await;
    let (a, b, c) = (sam.board("A", "AAA").await, sam.board("B", "BBB").await, sam.board("C", "CCC").await);
    for board in [&a, &b, &c] {
        sam.share(board, "ana", false).await;
    }
    sam.ok("move_project", json!({ "id": c.id, "index": 0 })).await;
    assert_eq!(sam.keys().await, ["CCC", "AAA", "BBB"]);
    sam.ok("move_project", json!({ "id": c.id, "index": 1 })).await;
    assert_eq!(sam.keys().await, ["AAA", "CCC", "BBB"]);
    assert_eq!(ana.keys().await, ["AAA", "BBB", "CCC"]);
}

#[tokio::test]
async fn a_new_project_starts_with_its_makers_labels() {
    let site = site();
    let sam = site.admin().await;
    let ana = site.invited(&sam, "ana").await;
    let put = |person: &Person<'_>, labels: Value| {
        let cookie = person.cookie.clone();
        let site = &site;
        async move {
            let headers = [("content-type", "application/json"), ("cookie", cookie.as_str())];
            site.send("PUT", "/api/me/labels", &headers, labels.to_string()).await.json()
        }
    };
    let labels = json!([{ "name": "Bug", "color": "red" }, { "name": "Idea", "color": "teal" }]);
    assert!(!refused(&put(&sam, labels.clone()).await));
    for bad in [
        json!([{ "name": " ", "color": "red" }]),
        json!([{ "name": "Bug", "color": "red" }, { "name": "bug", "color": "blue" }]),
        json!([{ "name": "Bug", "color": "mauve" }]),
    ] {
        assert!(refused(&put(&sam, bad).await));
    }
    assert_eq!(sam.get("/api/me/labels").await.json()["ok"], labels);

    let names = |labels: Value| -> Vec<String> {
        labels.as_array().unwrap().iter().map(|label| label["name"].as_str().unwrap().to_string()).collect()
    };
    let web = sam.board("Website", "WEB").await;
    assert_eq!(names(sam.ok("labels", json!({ "project_id": web.id })).await), ["Bug", "Idea"]);
    sam.tool_ok("create_project", json!({ "name": "By command", "key": "CMD" })).await;
    let projects = sam.tool_ok("list_projects", json!({})).await;
    assert_eq!((&projects[1]["key"], &projects[1]["labels"]), (&json!("CMD"), &json!(["Bug", "Idea"])));
    let garden = ana.board("Garden", "GAR").await;
    assert!(names(ana.ok("labels", json!({ "project_id": garden.id })).await).is_empty());

    // The labels are the board's from then on.
    put(&sam, json!([])).await;
    assert_eq!(names(sam.ok("labels", json!({ "project_id": web.id })).await), ["Bug", "Idea"]);
}

#[tokio::test]
async fn projects_that_were_here_first_are_the_admins() {
    let site = site();
    let outside = openboard_core::ProjectStore::open(site.app.store_path.clone()).unwrap();
    outside.create_project("From a Mac".into()).unwrap();
    let sam = site.admin().await;
    assert_eq!(sam.keys().await.len(), 1);
    // And one the command on the server makes later.
    let ana = site.invited(&sam, "ana").await;
    ana.board("Garden", "GAR").await;
    outside.create_project("By the command".into()).unwrap();
    assert!(site.app.look_for_changes());
    assert!(site.app.reconcile().unwrap());
    assert_eq!((sam.keys().await.len(), ana.keys().await.len()), (2, 1));
}

#[tokio::test]
async fn the_command_signs_in_through_the_browser() {
    let site = site();
    let sam = site.admin().await;
    let started = site.post("/api/cli/start", &[], json!({ "name": "openboard-cli on mac" })).await.json();
    let (device, code) = (started["ok"]["device"].clone(), started["ok"]["code"].clone());
    let finish = json!({ "device": device });
    assert!(site.post("/api/cli/finish", &[], finish.clone()).await.json()["ok"].is_null());
    assert_eq!(sam.post("/api/cli/see", json!({ "code": code })).await["ok"]["name"], "openboard-cli on mac");
    assert!(refused(&sam.post("/api/cli/approve", json!({ "code": "AAAA-AAAA" })).await));
    let typed = code.as_str().unwrap().to_lowercase();
    assert!(!refused(&sam.post("/api/cli/approve", json!({ "code": typed })).await));
    let given = site.post("/api/cli/finish", &[], finish.clone()).await.json();
    let bearer = format!("Bearer {}", given["ok"]["token"].as_str().unwrap());
    assert_eq!(site.send("GET", "/api/whoami", &[("authorization", &bearer)], "").await.status, StatusCode::OK);
    assert!(refused(&site.post("/api/cli/finish", &[], finish).await.json()), "given once");

    site.post("/api/logout", &[("authorization", &bearer)], json!({})).await;
    assert_eq!(site.send("GET", "/api/whoami", &[("authorization", &bearer)], "").await.status, 401);
}

#[tokio::test]
async fn other_sites_are_refused() {
    let site = site();
    let sam = site.admin().await;
    let body = json!({ "method": "projects", "args": {} });
    let cookie = ("cookie", sam.cookie.as_str());
    for origin in ["http://evil.example", "null", "http://board.home:81"] {
        let answer = site.post("/api/call", &[cookie, ("origin", origin)], body.clone()).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN, "{origin}");
    }
    let same = [cookie, ("origin", "http://board.home")];
    assert_eq!(site.post("/api/call", &same, body.clone()).await.status, StatusCode::OK);
    let proxied = [cookie, ("origin", "https://board.example"), ("x-forwarded-host", "board.example")];
    assert_eq!(site.post("/api/call", &proxied, body).await.status, StatusCode::OK);
}

#[tokio::test]
async fn attachments_go_up_and_come_down_without_running() {
    let site = site();
    let sam = site.admin().await;
    let board = sam.board("Website", "WEB").await;
    let id = board.task["id"].as_str().unwrap();
    let bearer = format!("Bearer {}", sam.token);
    let me = [("authorization", bearer.as_str())];
    // By the name people see, and by id.
    let page = site.send("POST", "/api/tasks/web-1/attachments?filename=a%20%22b%22.html", &me, "<script>").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.json());
    let image = site.send("POST", &format!("/api/tasks/{id}/attachments?filename=a.png"), &me, "png").await.json();
    assert_eq!(image["ok"]["mime_type"], "image/png");

    let path = |attachment: &Value| format!("/api/tasks/{id}/attachments/{}", attachment["id"].as_str().unwrap());
    let html = sam.get(&path(&page.json()["ok"])).await;
    assert_eq!(html.body, b"<script>");
    assert_eq!(html.headers[header::CONTENT_TYPE], "application/octet-stream");
    assert_eq!(html.headers[header::CONTENT_DISPOSITION], "attachment; filename*=UTF-8''a%20%22b%22.html");
    let png = sam.get(&path(&image["ok"])).await;
    assert_eq!(png.headers[header::CONTENT_TYPE], "image/png");
    assert!(png.headers[header::CONTENT_DISPOSITION].to_str().unwrap().starts_with("inline"));

    // A tool gets an address it can fetch, not a path on the server.
    let listed = sam.tool_ok("list_attachments", json!({ "id": "WEB-1" })).await;
    assert!(listed[0].get("path").is_none(), "{listed}");
    let fetched = site.send("GET", listed[0]["download"].as_str().unwrap(), &me, "").await;
    assert_eq!(fetched.status, StatusCode::OK);

    assert_eq!(sam.get(&format!("/api/tasks/{id}/attachments/none")).await.status, 404);
    assert_eq!(site.send("POST", "/api/tasks/WEB-99/attachments?filename=a", &me, "x").await.status, 404);
}

#[tokio::test]
async fn a_log_is_written_by_people_and_agents_and_each_adds_files_to_their_own() {
    let site = site();
    let sam = site.admin().await;
    let ana = site.invited(&sam, "ana").await;
    let board = sam.board("Website", "WEB").await;
    sam.share(&board, "ana", false).await;
    let task = &board.task["id"];
    let changes = *site.app.changes.borrow();

    let bearer = format!("Bearer {}", sam.token);
    let claude = [("authorization", bearer.as_str()), ("x-openboard-client", "claude")];
    let add = json!({ "tool": "add_log", "args": { "id": "web-1", "text": "Chose *X*" } });
    let entry = site.post("/api/tool", &claude, add).await.json()["ok"].clone();
    assert_eq!((&entry["task"], &entry["actor"]), (&json!("WEB-1"), &json!("claude (sam)")));
    assert!(*site.app.changes.borrow() > changes, "open pages hear of it");
    let upload = |entry: &Value, name: &str| {
        format!("/api/tasks/WEB-1/attachments?filename={name}&log={}", entry["id"].as_str().unwrap())
    };
    let file = site.send("POST", &upload(&entry, "a.png"), &claude, "png").await.json()["ok"].clone();
    assert_eq!(file["log_id"], entry["id"]);

    // Another client of the same person may; another person, or a name made to look like Sam's, may not.
    let codex = [("authorization", bearer.as_str()), ("x-openboard-client", "codex")];
    assert_eq!(site.send("POST", &upload(&entry, "b.txt"), &codex, "x").await.status, 200);
    let hers = format!("Bearer {}", ana.token);
    let posing = [("authorization", hers.as_str()), ("x-openboard-client", "claude (sam)")];
    assert_eq!(site.send("POST", &upload(&entry, "c.txt"), &posing, "x").await.status, 400);
    assert_eq!(site.send("POST", &upload(&json!({ "id": "none" }), "c.txt"), &claude, "x").await.status, 404);

    // A path would be one on the server.
    for files in [json!(["/etc/passwd"]), json!("/etc/passwd"), json!([1])] {
        let answer = sam.tool("add_log", json!({ "id": "WEB-1", "text": "x", "files": files })).await;
        assert!(answer["error"]["message"].as_str().unwrap().contains("openboard-cli log"), "{answer}");
    }
    let with_path = json!({ "task_id": task, "text": "From the page", "files": ["/etc/passwd"] });
    let theirs = ana.ok("add_log_entry", with_path).await;
    assert_eq!(theirs["actor"], "ana");
    let page = ("cookie", ana.cookie.as_str());
    assert_eq!(site.send("POST", &upload(&theirs, "d.txt"), &[page], "x").await.status, 200);
    assert_eq!(ana.ok("attachments", json!({ "task_id": task })).await.as_array().unwrap().len(), 3);

    // Tools get addresses they can fetch, wherever a file shows.
    let log = sam.tool_ok("get_log", json!({ "id": "WEB-1" })).await;
    let shown = sam.tool_ok("get_task", json!({ "id": "WEB-1" })).await;
    assert_eq!((&log["total"], &shown["log_total"]), (&json!(2), &json!(2)));
    assert!(log.get("attachments").is_none(), "{log}");
    for answer in [&log, &shown] {
        let file = &answer["log"][1]["files"][0];
        assert!(file.get("path").is_none(), "{answer}");
        assert_eq!(site.send("GET", file["download"].as_str().unwrap(), &claude, "").await.body, b"png");
    }
    let found = sam.tool_ok("search_tasks", json!({ "query": "task" })).await;
    assert!(found[0].get("log").is_none() && found[0].get("log_total").is_none(), "{found}");

    // A person can delete an entry, a tool can't.
    assert!(refused(&sam.tool("delete_log_entry", json!({ "id": entry["id"] })).await));
    sam.ok("delete_log_entry", json!({ "id": entry["id"] })).await;
    assert_eq!(sam.ok("task_log", json!({ "task_id": task })).await.as_array().unwrap().len(), 1);
    assert_eq!(sam.ok("attachments", json!({ "task_id": task })).await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn agents_work_over_http_under_their_own_name() {
    let site = site();
    let sam = site.admin().await;
    let ana = site.invited(&sam, "ana").await;
    sam.board("Website", "WEB").await;
    ana.board("Garden", "GAR").await;
    let request = |id: u32, method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    let bearer = format!("Bearer {}", sam.token);
    let me = ("authorization", bearer.as_str());

    let start =
        request(0, "initialize", json!({ "protocolVersion": "2025-06-18", "clientInfo": { "name": "claude é" } }));
    let started = site.post("/mcp", &[me], start).await;
    let id = started.headers["mcp-session-id"].to_str().unwrap().to_string();
    let session = [me, ("mcp-session-id", id.as_str())];
    let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    assert_eq!(site.post("/mcp", &session, ready).await.status, StatusCode::ACCEPTED);

    let tools = site.post("/mcp", &session, request(1, "tools/list", json!({}))).await.json();
    let names: Vec<&str> =
        tools["result"]["tools"].as_array().unwrap().iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert!(names.contains(&"claim_task") && !names.contains(&"add_attachment"), "{names:?}");
    assert!(names.contains(&"add_log") && names.contains(&"get_log"), "{names:?}");
    let run = async |name: &str, arguments: Value| {
        let call = request(2, "tools/call", json!({ "name": name, "arguments": arguments }));
        site.post("/mcp", &session, call).await.json()["result"].clone()
    };
    for (name, arguments) in [
        ("add_attachment", json!({ "id": "WEB-1", "path": "/etc/passwd" })),
        ("delete_task", json!({ "id": "WEB-1" })),
        ("update_project", json!({ "project": "WEB", "name": "x" })),
        ("release_task", json!({ "id": "WEB-1" })),
        ("add_log", json!({ "id": "WEB-1" })),
        ("add_log", json!({ "id": "WEB-1", "text": "x", "files": ["/etc/passwd"] })),
        ("add_log", json!({ "id": "GAR-1", "text": "x" })),
        ("get_task", json!({ "id": "GAR-1" })),
        ("update_task", json!({ "id": "GAR-1", "title": "x" })),
    ] {
        assert_eq!(run(name, arguments).await["isError"], true, "{name}");
    }
    assert_eq!(run("update_task", json!({ "id": "WEB-1", "title": "Written" })).await["isError"], false);
    let history = sam.tool_ok("get_history", json!({ "id": "WEB-1", "actor": "claude é (sam)" })).await;
    assert_eq!(history["history"][0]["to"], "Written", "{history}");

    // A claim is the session's that made it, on the server as on one machine.
    let claimed = run("claim_task", json!({ "id": "WEB-1", "agent": "claude" })).await;
    let claimed: Value = serde_json::from_str(claimed["content"][0]["text"].as_str().unwrap()).unwrap();
    assert!(claimed["claim"].is_string());
    assert_eq!(run("claim_task", json!({ "id": "WEB-1", "agent": "codex" })).await["isError"], true);

    // Clients that made up a session, or lost it, still work, without a name.
    for id in ["gone", "x.zz", "x.c3", "x.é"] {
        let ping = request(3, "ping", json!({}));
        let id = axum::http::HeaderValue::from_bytes(id.as_bytes()).unwrap();
        let request = Request::post("/mcp")
            .header("authorization", &bearer)
            .header("content-type", "application/json")
            .header("mcp-session-id", id)
            .body(Body::from(ping.to_string()))
            .unwrap();
        assert_eq!(site.router.clone().oneshot(request).await.unwrap().status(), StatusCode::OK);
    }
    assert_eq!(site.send("DELETE", "/mcp", &session, "").await.status, StatusCode::NO_CONTENT);
    assert_eq!(site.send("GET", "/mcp", &session, "").await.status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn exports_import_again_and_backups_are_pruned() {
    let site = site();
    let sam = site.admin().await;
    let board = sam.board("Website", "WEB").await;
    for name in [board.id.as_str().unwrap(), "web"] {
        let one = sam.get(&format!("/api/export?project={name}")).await;
        assert!(one.headers[header::CONTENT_DISPOSITION].to_str().unwrap().contains("Website%20"));
    }
    let all = String::from_utf8(sam.get("/api/export").await.body).unwrap();
    let summary = sam.ok("import_json", json!({ "json": all, "mode": "replace" })).await;
    assert_eq!(summary, json!({ "projects": 1, "tasks": 1 }));
    assert_eq!(sam.keys().await, ["WEB"]);

    let folder = site.folder.join("Backups");
    std::fs::create_dir_all(&folder).unwrap();
    for day in 1..=20 {
        std::fs::write(folder.join(format!("OpenBoard 2020-01-{day:02}T00-00-00.json")), "{}").unwrap();
    }
    std::fs::write(folder.join("mine.json"), "{}").unwrap();
    let made = backup::back_up(&site.app).unwrap();
    let listed = sam.get("/api/backups").await.json();
    assert_eq!(listed["ok"]["count"], 14);
    assert!(made.exists() && folder.join("mine.json").exists() && folder.join("accounts.sqlite").exists());
    assert!(!folder.join("OpenBoard 2020-01-07T00-00-00.json").exists());
}

#[tokio::test]
async fn pages_fall_back_to_the_app_and_the_api_does_not() {
    let site = site();
    let page = site.send("GET", "/p/WEB/board", &[], "").await;
    assert_eq!((page.status, page.body.as_slice()), (StatusCode::OK, b"<title>OpenBoard</title>".as_slice()));
    assert_eq!(page.headers[header::CACHE_CONTROL], "no-cache");
    assert!(page.headers.contains_key(header::CONTENT_SECURITY_POLICY));
    let script = site.send("GET", "/assets/app-1.js", &[], "").await;
    assert!(script.headers[header::CACHE_CONTROL].to_str().unwrap().contains("immutable"));
    assert_eq!(site.send("GET", "/assets/gone.js", &[], "").await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.send("GET", "/api/nothing", &[], "").await.status, StatusCode::NOT_FOUND);
}
