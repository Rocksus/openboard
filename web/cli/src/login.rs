//! Signing in, and where the sign-in is kept: one file only this user can read.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::client::Client;

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn file() -> Result<PathBuf, String> {
    let folder = if cfg!(windows) {
        setting("APPDATA").map(PathBuf::from)
    } else {
        setting("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(setting("HOME")?).join(".config")))
    };
    Ok(folder.ok_or("No home folder to keep the sign-in in.")?.join("openboard-cli").join("login.json"))
}

/// The server and the token to use: the environment's, or the ones `login` kept.
pub fn saved() -> Result<(String, String), String> {
    if let (Some(server), Some(token)) = (setting("OPENBOARD_SERVER"), setting("OPENBOARD_TOKEN")) {
        return Ok((server.trim_end_matches('/').to_string(), token.trim().to_string()));
    }
    let kept = std::fs::read_to_string(file()?).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let field = |name: &str| kept.as_ref()?[name].as_str().map(str::to_string);
    field("server")
        .zip(field("token"))
        .ok_or_else(|| "Not signed in. Run `openboard-cli login http://SERVER:8080`.".to_string())
}

fn keep(server: &str, token: &str) -> Result<(), String> {
    let path = file()?;
    let problem = |error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(problem)?;
    }
    // Written beside and moved over, so that it is never there with wider permissions or half written.
    let fresh = path.with_extension("json.new");
    let _ = std::fs::remove_file(&fresh);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(&fresh).map_err(problem)?;
    writeln!(out, "{}", json!({ "server": server, "token": token })).map_err(problem)?;
    drop(out);
    std::fs::rename(&fresh, &path).map_err(problem)
}

pub fn login(args: &[&str]) -> Result<(), String> {
    let (address, by_token) = match args {
        [address] => (address, false),
        [address, "--token"] | ["--token", address] => (address, true),
        _ => return Err("Usage: openboard-cli login <URL> [--token]".into()),
    };
    let client = Client::find(address)?;
    if client.server.starts_with("http://") && !["localhost", "127.0.0.1"].iter().any(|own| client.server.contains(own))
    {
        eprintln!("{} isn't encrypted: fine on a network you trust, not over the internet.", client.server);
    }
    let token = if by_token { read_token()? } else { approve(&client)? };
    let signed_in = Client::new(client.server.clone(), token.clone());
    let me = signed_in.get("/api/whoami").map_err(|error| format!("The server refused the token. {error}"))?;
    keep(&client.server, &token)?;
    println!("{}", json!({ "server": client.server, "name": me["name"] }));
    Ok(())
}

/// From stdin, not an argument: those end up in the shell's history and in process lists.
fn read_token() -> Result<String, String> {
    eprintln!("Paste the token and press Return:");
    let mut token = String::new();
    std::io::stdin().read_line(&mut token).map_err(|error| error.to_string())?;
    match token.trim() {
        "" => Err("No token given.".into()),
        token => Ok(token.to_string()),
    }
}

/// Shows a code, and waits until the person approves it in a browser that is signed in.
fn approve(client: &Client) -> Result<String, String> {
    let started = client.post("/api/cli/start", &json!({ "name": format!("openboard-cli on {}", machine()) }))?;
    let (code, device) = (started["code"].as_str().unwrap_or_default(), &started["device"]);
    let page = format!("{}/cli?code={code}", client.server);
    eprintln!("Approve this sign-in in your browser. The code is {code}\n\n  {page}\n");
    open(&page);
    let end = Instant::now() + Duration::from_secs(started["seconds"].as_u64().unwrap_or(600));
    while Instant::now() < end {
        std::thread::sleep(Duration::from_secs(1));
        let answer = client.post("/api/cli/finish", &json!({ "device": device }))?;
        if let Some(token) = answer["token"].as_str() {
            return Ok(token.to_string());
        }
    }
    Err("Nobody approved it in time. Run it again.".into())
}

fn machine() -> String {
    let asked = Command::new("hostname").output().ok().and_then(|out| String::from_utf8(out.stdout).ok());
    let name = asked.unwrap_or_default().trim().to_string();
    if name.is_empty() { "a computer".into() } else { name }
}

/// Best effort: over SSH there is no browser, and the address is on the screen.
fn open(page: &str) {
    if setting("OPENBOARD_NO_BROWSER").is_some() {
        return;
    }
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else {
        Command::new("xdg-open")
    };
    let _ = command.arg(page).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

pub fn logout() -> Result<(), String> {
    let path = file()?;
    if !path.exists() {
        return Err("Not signed in.".into());
    }
    let (server, token) = saved()?;
    let told = Client::new(server.clone(), token).post("/api/logout", &json!({}));
    std::fs::remove_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    if let Err(error) = told {
        return Err(format!("Forgotten here, but the token still works: revoke it in Settings on {server}. {error}"));
    }
    println!("{}", json!({ "signed_out": server }));
    Ok(())
}
