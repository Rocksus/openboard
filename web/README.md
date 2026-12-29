# OpenBoard on your own server

The same board in the browser, for you and the people you share projects with, and one address for
your agents and your terminal. A Svelte page (`ui/`), a Rust server on the original's core (`server/`),
and a separate client (`cli/`, the `openboard-cli` command).

## Run it

On the server, from the repository root:

```bash
docker compose up -d --build
```

Open `http://YOUR-SERVER:8080` right away: **whoever opens it first makes the admin's account.** After
that nobody can sign up without an invite link from Settings › People.

The port is in `compose.yaml`; set `TZ` for the names of the daily backups. To update: `git pull`, then
the same command. A new version can change the board's file so that older ones can't open it: make a backup
first if you may want to go back.

The board, the accounts, attached files, and backups are in the `data` volume. The server writes a daily
backup beside the board, and Settings › Data makes one or downloads an export at any time. A copy of the
whole volume is the only backup that also survives the disk.

### HTTPS

Over plain HTTP, passwords and tokens can be read by others on the network. That may be fine at home; for
anything else put a reverse proxy with a certificate (Caddy, Traefik, Tailscale Serve) in front. It has to
pass the `Host` (or `X-Forwarded-Host`) and `X-Forwarded-Proto` headers, and not buffer responses, since
changes arrive as a stream. Don't open port 8080 to the internet.

### Bring your data from the native app

**The board only:** export in the native app, then import the file in Settings › Data (admin only).

**With attached files and history:** copy the whole folder, before the server's first start.

1. Quit OpenBoard on the Mac, and any agent that runs `openboard mcp`.
2. Copy the folder to the repository on the server:
   `scp -r ~/"Library/Application Support/OpenBoard" YOUR-SERVER:openboard/from-mac`
3. On the server:

   ```bash
   docker compose build
   docker compose run --rm -v ./from-mac:/from:ro openboard cp -R /from/. /data/
   docker compose up -d
   ```

The first account owns every project that came along. From then on there are two boards: the native apps
don't sync with the server, and can't open its board or exports, which have logs in them.

## People and projects

- Whoever creates a project owns it. Owners share it (Share, on its Overview) with others who have an
  account, as members or owners.
- Members work on the board: work items, lanes, labels, modules. Owners also change the project's
  settings, share, archive, and delete it.
- Labels belong to the board. A new project starts with a copy of its creator's Settings › Default labels.
- The admin invites and removes people, and sees only projects shared with them. Backups and full exports
  hold everyone's projects, though, and whoever runs the server can read its files.

## From the terminal: `openboard-cli`

It holds no board of its own, unlike `openboard`, and works on any computer that reaches the server.

```bash
cargo install --path web/cli                      # with Rust
docker build --target cli --output . .            # or on Linux without it: leaves ./openboard-cli

openboard-cli login http://YOUR-SERVER:8080       # opens the browser; approve the code it shows
openboard-cli projects
openboard-cli add WEB "Fix the footer links" --label Bug
openboard-cli attach WEB-12 ./screenshot.png
openboard-cli log WEB-12 "Wrapped the links instead of a menu" --file ./after.png
```

It takes the commands in [AGENTS.md](../AGENTS.md), without those for sync and connectors, and adds
`login`, `logout`, `whoami`, and `download`. For scripts, set `OPENBOARD_SERVER` and `OPENBOARD_TOKEN`
instead of signing in.

## Agents over MCP

On a computer signed in with `openboard-cli`, no token to copy:

```bash
claude mcp add openboard -- openboard-cli mcp
```

Or straight over HTTP, with a token from Settings › Connections:

```bash
claude mcp add --transport http openboard http://YOUR-SERVER:8080/mcp --header "Authorization: Bearer TOKEN"
```

A token works as the person who made it, on the projects they have. It can't share projects, change
accounts, or make more tokens, and it can be revoked in Settings › Connections. History names both, like
`claude (sam)`.

## Logs

Every work item has a log beside its details and history: agents write what they did and decided there, and
so can you, with files. New entries show up live. An entry can't be edited; anyone in the project can delete
one, with its files, and History keeps whose it was but not what it said.

Agents add files by path with `openboard-cli mcp` or `openboard-cli log --file`. A client that connects
straight over HTTP adds the entry first, then sends each file to it:

```bash
curl -H "Authorization: Bearer $TOKEN" --data-binary @after.png \
  "http://YOUR-SERVER:8080/api/tasks/WEB-12/attachments?filename=after.png&log=ENTRY_ID"
```

## Linked commits

Mount your repositories (the commented line in `compose.yaml`) and give a project its path in the
container. Only the admin can set the path, since it's a folder on the server.

## What it doesn't have

Connectors, sync with the native apps, assignees, and most of the keyboard shortcuts: ⌘K or Ctrl K
searches, Esc closes.

## Working on it

```bash
cd web/ui && npm ci && npm run build && cd ..     # the page the server serves
OPENBOARD_STORE=/tmp/web/OpenBoard.sqlite OPENBOARD_LISTEN=127.0.0.1:8080 cargo run -p openboard-web
cd ui && npm run dev                              # the page with live reload, on that server
```

Always set `OPENBOARD_STORE`: without it the server opens the native app's own board, and changes it so that
the app can't open it any more.

| Setting | Means | In Docker |
| --- | --- | --- |
| `OPENBOARD_STORE` | the board; `accounts.sqlite`, `attachments/`, and `Backups/` are beside it | `/data/OpenBoard.sqlite` |
| `OPENBOARD_LISTEN` | address and port | `0.0.0.0:8080` |
| `OPENBOARD_UI` | the built page | `/usr/share/openboard` |
| `OPENBOARD_BACKUPS` | `off` stops the daily backup | on |

Checks: `npm run check && npm test` in `web/ui`; `cargo fmt --check`, `cargo clippy --all-targets`, and
`cargo build && cargo test` in `web` (the client's tests start the built server).
