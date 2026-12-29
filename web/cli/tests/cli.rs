//! The command against the real server, each in its own process. Needs the server built first:
//! `cargo build && cargo test`.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

struct Server {
    folder: PathBuf,
    address: String,
    process: Child,
    cookie: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Server {
    /// With an account, `sam`, and that person's browser session.
    fn start(name: &str) -> Self {
        let cli = Path::new(env!("CARGO_BIN_EXE_openboard-cli"));
        let program = cli.with_file_name(format!("openboard{}", std::env::consts::EXE_SUFFIX));
        assert!(program.exists(), "Build the server first: cargo build");
        let folder = std::env::temp_dir().join(format!("openboard-cli-{name}-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("ui")).unwrap();
        std::fs::write(folder.join("ui/index.html"), "").unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let address = format!("http://127.0.0.1:{port}");
        let process = Command::new(program)
            .env("OPENBOARD_STORE", folder.join("OpenBoard.sqlite"))
            .env("OPENBOARD_UI", folder.join("ui"))
            .env("OPENBOARD_LISTEN", format!("127.0.0.1:{port}"))
            .env("OPENBOARD_BACKUPS", "off")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Self { folder, address, process, cookie: String::new() };
        for _ in 0..200 {
            if ureq::get(format!("{}/api/health", server.address)).call().is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let account = json!({ "name": "sam", "password": "correct horse" });
        let made = ureq::post(format!("{}/api/setup", server.address)).send_json(account).unwrap();
        let cookie = made.headers()["set-cookie"].to_str().unwrap();
        server.cookie = cookie.split(';').next().unwrap().to_string();
        server
    }

    fn browser(&self, path: &str, body: Value) -> Value {
        let request = ureq::post(format!("{}{path}", self.address)).header("cookie", &self.cookie);
        request.send_json(body).unwrap().body_mut().read_json().unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_openboard-cli"));
        command
            .args(args)
            .current_dir(&self.folder)
            .env("XDG_CONFIG_HOME", self.folder.join("config"))
            .env("APPDATA", self.folder.join("config"))
            .env("OPENBOARD_NO_BROWSER", "1")
            .env_remove("OPENBOARD_ACTOR")
            .env_remove("OPENBOARD_SERVER")
            .env_remove("OPENBOARD_TOKEN");
        command
    }

    fn ok(&self, args: &[&str]) -> Value {
        let output = self.command(args).output().unwrap();
        assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn refused(&self, args: &[&str]) -> String {
        let Output { status, stdout, stderr } = self.command(args).output().unwrap();
        assert!(!status.success() && stdout.is_empty(), "{args:?}: {}", String::from_utf8_lossy(&stdout));
        String::from_utf8(stderr).unwrap()
    }

    /// As a person would: run it, read the code, and approve that in the browser.
    fn sign_in(&self) {
        let mut login = self.command(&["login", &format!("{}/", self.address)]);
        let mut login = login.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let lines = BufReader::new(login.stderr.take().unwrap()).lines().map_while(Result::ok);
        let code = lines.filter_map(|line| Some(line.split_once("?code=")?.1.trim().to_string())).next().unwrap();
        assert_eq!(self.browser("/api/cli/approve", json!({ "code": code }))["ok"], Value::Null);
        assert!(login.wait().unwrap().success());
    }
}

#[test]
fn works_on_a_server_as_openboard_does_on_a_file() {
    let server = Server::start("works");
    assert!(server.refused(&["projects"]).contains("Not signed in"));
    assert!(server.refused(&["login", "127.0.0.1"]).contains("whole address"));
    server.sign_in();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let kept = std::fs::metadata(server.folder.join("config/openboard-cli/login.json")).unwrap();
        assert_eq!(kept.permissions().mode() & 0o777, 0o600);
    }
    assert_eq!(server.ok(&["whoami"])["name"], "sam");

    server.ok(&["project-add", "Website", "--key", "WEB"]);
    server.ok(&["label-add", "WEB", "Bug", "--color", "red"]);
    let made = server.ok(&["add", "WEB", "Fix", "the", "header", "--label", "Bug", "--priority", "high"]);
    assert_eq!((&made["id"], &made["labels"]), (&json!("WEB-1"), &json!(["Bug"])));
    assert_eq!(server.ok(&["tasks", "WEB"]).as_array().unwrap().len(), 1);
    assert_eq!(server.ok(&["next"])["id"], "WEB-1");
    let renamed = server.command(&["edit", "WEB-1", "--title", "Fixed"]).env("OPENBOARD_ACTOR", "codex").output();
    assert!(renamed.unwrap().status.success());
    let history = server.ok(&["history", "WEB-1", "--actor", "codex (sam)"]);
    assert_eq!(history["history"][0]["to"], "Fixed", "{history}");

    // Mistakes are answered in this command's name, by the parser and by the server.
    assert!(server.refused(&["show"]).contains("Usage: openboard-cli show"));
    assert!(server.refused(&["show", "WEB-9"]).contains("WEB-9"));
    assert!(server.refused(&["delete", "WEB-1"]).contains("openboard-cli delete WEB-1 --yes"));
    for args in
        [&["batch"][..], &["changes"], &["connector", "list"], &["import", "x"], &["tasks", "WEB", "--store", "x"]]
    {
        server.refused(args);
    }

    // Files, whose names come from others.
    std::fs::write(server.folder.join("a b.txt"), "hello").unwrap();
    let file = server.ok(&["attach", "WEB-1", "a b.txt", "--name", "é ü.txt"]);
    let id = file["id"].as_str().unwrap();
    assert_eq!(server.ok(&["attachments", "WEB-1"])[0]["filename"], "é ü.txt");
    server.ok(&["download", "WEB-1", id]);
    assert_eq!(std::fs::read_to_string(server.folder.join("é ü.txt")).unwrap(), "hello");
    server.refused(&["download", "WEB-1", id]);
    server.ok(&["download", "WEB-1", id, "copy.txt"]);
    assert!(server.folder.join("copy.txt").exists());

    // The log, with files of this machine. One that isn't there stops the entry too.
    let plain = server.ok(&["log", "WEB-1", "Started"]);
    assert_eq!((&plain["actor"], &plain["files"]), (&json!("cli (sam)"), &json!([])));
    assert!(server.refused(&["log", "WEB-1", "x", "--file", "a b.txt", "--file", "none.txt"]).contains("none.txt"));
    assert!(server.refused(&["log", "WEB-9", "x", "--file", "a b.txt"]).contains("WEB-9"));
    let entry = server.ok(&["log", "WEB-1", "Chose", "X", "--file", "a b.txt", "--file", "copy.txt"]);
    assert_eq!((&entry["text"], entry["files"].as_array().unwrap().len()), (&json!("Chose X"), 2));
    let log = server.ok(&["logs", "WEB-1"]);
    assert_eq!((&log["total"], &log["log"][0]["files"][0]["filename"]), (&json!(2), &json!("a b.txt")));
    let id = log["log"][0]["files"][0]["id"].as_str().unwrap();
    server.ok(&["download", "WEB-1", id, "from-log.txt"]);
    assert_eq!(std::fs::read_to_string(server.folder.join("from-log.txt")).unwrap(), "hello");
    assert!(server.refused(&["detach", "WEB-1", id]).contains("part of a log entry"));

    server.ok(&["export", "web.json", "--project", "WEB"]);
    let exported: Value =
        serde_json::from_str(&std::fs::read_to_string(server.folder.join("web.json")).unwrap()).unwrap();
    assert_eq!(exported["projects"][0]["key"], "WEB");
    let issues =
        r#"[{"number":7,"title":"From GitHub","body":"","state":"OPEN","labels":[],"url":"https://a.example/7"}]"#;
    std::fs::write(server.folder.join("issues.json"), issues).unwrap();
    server.ok(&["import-file", "WEB", "issues.json"]);
    assert_eq!(server.ok(&["search", "GitHub"]).as_array().unwrap().len(), 1);

    let (server_address, token) = {
        let kept = std::fs::read_to_string(server.folder.join("config/openboard-cli/login.json")).unwrap();
        let kept: Value = serde_json::from_str(&kept).unwrap();
        (kept["server"].as_str().unwrap().to_string(), kept["token"].as_str().unwrap().to_string())
    };
    server.ok(&["logout"]);
    assert!(server.refused(&["projects"]).contains("Not signed in"));
    let revoked =
        server.command(&["projects"]).env("OPENBOARD_SERVER", server_address).env("OPENBOARD_TOKEN", token).output();
    assert!(String::from_utf8(revoked.unwrap().stderr).unwrap().contains("revoked"));
}

#[test]
fn an_agent_here_works_there_through_mcp() {
    let server = Server::start("mcp");
    // With a token made in the browser this time, read from stdin.
    let token = server.browser("/api/me/tokens", json!({ "name": "laptop" }))["ok"].as_str().unwrap().to_string();
    let mut login = server.command(&["login", &server.address, "--token"]);
    let mut login = login.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    writeln!(login.stdin.take().unwrap(), "{token}").unwrap();
    assert!(login.wait().unwrap().success());
    server.ok(&["project-add", "Website", "--key", "WEB"]);
    server.ok(&["add", "WEB", "Write"]);

    let mut bridge = server.command(&["mcp"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let call = |id: u32, name: &str, arguments: Value| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let mut input = bridge.stdin.take().unwrap();
    let start = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "clientInfo": { "name": "claude é" } } });
    writeln!(input, "{start}").unwrap();
    writeln!(input, "{}", json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).unwrap();
    writeln!(input, "not json").unwrap();
    writeln!(input, "{}", call(2, "update_task", json!({ "id": "WEB-1", "title": "Written" }))).unwrap();
    writeln!(input, "{}", call(3, "get_task", json!({ "id": "WEB-9" }))).unwrap();
    std::fs::write(server.folder.join("shot.png"), "png").unwrap();
    let logged =
        |id: u32, task: &str, file: &str| call(id, "add_log", json!({ "id": task, "text": "See", "files": [file] }));
    writeln!(input, "{}", logged(4, "WEB-1", "shot.png")).unwrap();
    writeln!(input, "{}", logged(5, "WEB-1", "none.png")).unwrap();
    writeln!(input, "{}", logged(6, "WEB-9", "shot.png")).unwrap();
    drop(input);
    let output = String::from_utf8(bridge.wait_with_output().unwrap().stdout).unwrap();
    let answers: Vec<Value> = output.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(answers.len(), 7, "{output}");
    assert_eq!(answers[0]["result"]["serverInfo"]["name"], "openboard");
    assert_eq!(answers[1]["error"]["code"], -32700);
    assert_eq!((&answers[2]["id"], &answers[2]["result"]["isError"]), (&json!(2), &json!(false)));
    assert_eq!(answers[3]["result"]["isError"], true);
    let history = server.ok(&["history", "WEB-1", "--actor", "claude é (sam)"]);
    assert_eq!(history["history"][0]["to"], "Written");

    // An agent's files are on this machine: the bridge sends them after the entry.
    assert_eq!((&answers[4]["id"], &answers[4]["result"]["isError"]), (&json!(4), &json!(false)), "{output}");
    let entry: Value = serde_json::from_str(answers[4]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!((&entry["actor"], &entry["files"][0]["filename"]), (&json!("claude é (sam)"), &json!("shot.png")));
    for (answer, says) in [(&answers[5], "none.png"), (&answers[6], "WEB-9")] {
        assert_eq!(answer["result"]["isError"], true);
        assert!(answer["result"]["content"][0]["text"].as_str().unwrap().contains(says), "{answer}");
    }
    let log = server.ok(&["logs", "WEB-1"]);
    assert_eq!((&log["total"], log["log"][0]["files"].as_array().unwrap().len()), (&json!(1), 1), "{log}");
}
