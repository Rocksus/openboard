//! `openboard-cli`: the `openboard` command against a server (`web/server`) instead of a file on this
//! machine. The words are the core's own (`parse_command`); this sends them on under a token, and
//! does the parts that touch this machine: signing in, and files going up and down.

mod client;
mod login;

use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use openboard_core::agent::{self, Command};
use serde_json::{Value, json};

use client::Client;

const HELP: &str = "openboard-cli: OpenBoard on a server, from this machine.

  openboard-cli login http://SERVER:8080     sign in: approve it in the browser
  openboard-cli login URL --token            sign in with a token, read from stdin
  openboard-cli whoami                       the server and the person
  openboard-cli logout                       forget the sign-in, here and on the server
  openboard-cli mcp                          MCP on stdin and stdout, for agents on this machine:
                                             claude mcp add openboard -- openboard-cli mcp
  openboard-cli download WEB-12 ATTACHMENT_ID [PATH]
                                             save an attached file

Everything else is as with `openboard` below, on the projects you have on that server. Not here:
--store, repository paths of this machine, connectors, changes, apply, batch, and import (use the web
app's Settings). OPENBOARD_SERVER and OPENBOARD_TOKEN stand in for signing in, as in a CI job.
OPENBOARD_ACTOR names the client in History.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("openboard-cli: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["login", ref rest @ ..] => return login::login(rest),
        ["logout"] => return login::logout(),
        ["whoami"] => {
            let client = Client::signed_in()?;
            let me = client.get("/api/whoami")?;
            return print(&json!({ "server": client.server, "name": me["name"], "admin": me["admin"] }));
        }
        ["download", task, attachment, ref rest @ ..] if rest.len() <= 1 => {
            return download(task, attachment, rest.first().copied());
        }
        ["download", ..] => return Err("Usage: openboard-cli download <ID> <ATTACHMENT_ID> [PATH]".into()),
        _ => {}
    }
    if words.contains(&"--store") {
        return Err("--store is for `openboard`, which works on a file. This works on a server.".into());
    }
    // The parser speaks as `openboard`.
    let own_name = |text: String| text.replace("openboard ", "openboard-cli ");
    match agent::parse_command(args).map_err(|error| own_name(error.to_string()))? {
        Command::Help => {
            print!("{HELP}\n{}\n", agent::guide());
            Ok(())
        }
        Command::Refused(message) => Err(own_name(message)),
        Command::Mcp => serve_mcp(),
        Command::Tool("add_attachment", args) => attach(&args),
        Command::Tool("export_data", args) => export(&args),
        Command::Tool("import_data", _) => {
            Err("An admin imports an export file in the web app, in Settings under Data.".into())
        }
        Command::Tool("import_file", mut args) => {
            let path = args["path"].as_str().unwrap_or_default().to_string();
            args["content"] = json!(std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?);
            tool("import_file", &args)
        }
        Command::Tool(name, args) => tool(name, &args),
        Command::Changes { .. } | Command::Apply | Command::Batch | Command::Connector(_) => {
            Err(format!("`{}` works on a store on this machine only: use `openboard`.", words[0]))
        }
    }
}

fn tool(name: &str, args: &Value) -> Result<(), String> {
    print(&Client::signed_in()?.post("/api/tool", &json!({ "tool": name, "args": args }))?)
}

fn print(value: &Value) -> Result<(), String> {
    println!("{}", serde_json::to_string_pretty(value).unwrap_or_default());
    Ok(())
}

fn attach(args: &Value) -> Result<(), String> {
    let path = Path::new(args["path"].as_str().unwrap_or_default());
    let problem = |error: std::io::Error| format!("{}: {error}", path.display());
    let file = std::fs::File::open(path).map_err(problem)?;
    if !file.metadata().map_err(problem)?.is_file() {
        return Err(format!("{} isn't a file.", path.display()));
    }
    let name = args["filename"].as_str().map(str::to_string);
    let name = name.or_else(|| Some(path.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    let task = args["id"].as_str().unwrap_or_default();
    let to = format!("/api/tasks/{}/attachments?filename={}", encode(task), encode(&name));
    print(&Client::signed_in()?.upload(&to, &file)?)
}

fn download(task: &str, attachment: &str, to: Option<&str>) -> Result<(), String> {
    let client = Client::signed_in()?;
    let files = client.post("/api/tool", &json!({ "tool": "list_attachments", "args": { "id": task } }))?;
    let file = files.as_array().into_iter().flatten().find(|file| file["id"] == attachment);
    let name = file.and_then(|file| file["filename"].as_str());
    let name = name.ok_or_else(|| format!("{task} has no attachment {attachment}."))?;
    // Only the last part: a name with folders in it, made by someone else, mustn't pick where it goes.
    let name = name.rsplit(['/', '\\']).next().filter(|name| !["", ".", ".."].contains(name)).unwrap_or("attachment");
    let to = match to {
        Some(path) if Path::new(path).is_dir() => Path::new(path).join(name),
        Some(path) => path.into(),
        None => name.into(),
    };
    let from = format!("/api/tasks/{}/attachments/{}", encode(task), encode(attachment));
    let mut body = client.download(&from)?;
    let problem = |error: std::io::Error| format!("{}: {error}", to.display());
    let mut out = std::fs::File::create_new(&to).map_err(problem)?;
    std::io::copy(&mut body, &mut out).map_err(problem)?;
    print(&json!({ "saved": to }))
}

fn export(args: &Value) -> Result<(), String> {
    let query = args["project"].as_str().map(|project| format!("?project={}", encode(project))).unwrap_or_default();
    let mut json = String::new();
    let mut body = Client::signed_in()?.download(&format!("/api/export{query}"))?;
    body.read_to_string(&mut json).map_err(|error| error.to_string())?;
    match args["file"].as_str() {
        Some(path) => {
            std::fs::write(path, json).map_err(|error| format!("{path}: {error}"))?;
            print(&json!({ "exported": path }))
        }
        None => {
            println!("{json}");
            Ok(())
        }
    }
}

/// Hands each message on to the server's MCP endpoint, so an agent here needs no token of its own.
fn serve_mcp() -> Result<(), String> {
    let client = Client::signed_in()?;
    let mut session = None;
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(message) => match client.mcp(&message, &mut session) {
                Ok(answer) => answer,
                // A notification gets no answer, not even that it failed.
                Err(error) => message.get("id").map(|id| problem(id, -32000, &error)),
            },
            Err(error) => Some(problem(&Value::Null, -32700, &format!("Parse error: {error}"))),
        };
        if let Some(answer) = answer
            && writeln!(out, "{answer}").and_then(|()| out.flush()).is_err()
        {
            break;
        }
    }
    Ok(())
}

fn problem(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// For one part of a path or query.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
