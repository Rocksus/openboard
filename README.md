<p align="center">
  <img src="site/shared/icons/columns-light.png" alt="" width="96" height="96">
</p>

<h1 align="center">OpenBoard, self-hosted</h1>

<p align="center"><b>Plan. Organize. Execute.</b><br>
A project board on your own server, for you, the people you work with, and your AI agents.</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#from-the-terminal">Terminal</a> ·
  <a href="#agents-over-mcp">Agents</a> ·
  <a href="web/README.md">Server guide</a> ·
  <a href="#native-apps">Native apps</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="web/screenshots/board-dark.jpg">
    <img src="web/screenshots/board-light.jpg" alt="A project's Kanban board in the browser, with its modules and labels in the sidebar and a work item open on the right." width="900">
  </picture>
</p>

This is a fork of [igorsyrbu/openboard](https://github.com/igorsyrbu/openboard), a native project manager
for one person on macOS, Windows, and Linux. It adds a web app with accounts and shared projects, MCP over
HTTP, and `openboard-cli`, a client for other computers. The rules and the data format are the original's:
the server runs the same Rust core.

## Quick start

You need Docker with Compose.

```bash
git clone https://github.com/Rocksus/openboard
cd openboard
docker compose up -d --build
```

Open `http://YOUR-SERVER:8080` right away: **whoever opens it first makes the admin's account.** After that,
people join by invite link only.

To look around with test data, import `samples/sample-data.json` in Settings › Data.

> [!IMPORTANT]
> The server speaks plain HTTP. Beyond a network you trust, put a reverse proxy with HTTPS in front, and
> don't open port 8080 to the internet. See [HTTPS](web/README.md#https).

The [server guide](web/README.md) covers updates, backups, HTTPS, and moving your data from a native app.

## Features

- **Kanban, List, or swimlanes.** Your own lanes, and cards you drag with a mouse or a finger. It works on
  phones, in light and dark.
- **Live.** What someone else or an agent changes shows on your board right away.
- **Work items** with ids like `WEB-12`, types, priorities, labels, due dates, modules, links, attachments,
  and Markdown notes with checklists and highlighted code.
- **Shared projects.** Owners add people as members or owners. Everyone sees only the projects they're in.
- **Labels belong to the board.** A new project starts with a copy of your default labels.
- **History** of every change: what it was, what it became, and who did it, down to `claude (sam)`. Any
  change can be restored.
- **Home** shows what's overdue, due this week, and in progress across your projects. ⌘K or Ctrl K searches
  them all.
- **A theme per project**, with up to three colors and an icon or emoji.
- **Your data:** SQLite files in one volume, daily backups, and JSON export.

## From the terminal

`openboard-cli` works on any computer that reaches the server. It keeps no board of its own.

```bash
cargo install --path web/cli                  # needs Rust 1.91 or later
openboard-cli login http://YOUR-SERVER:8080   # approve it in the browser
openboard-cli projects
openboard-cli add WEB "Fix the footer links" --label Bug
```

On Linux without Rust, `docker build --target cli --output . .` leaves the program in the current folder.

## Agents over MCP

On a computer that's signed in, there's no token to copy:

```bash
claude mcp add openboard -- openboard-cli mcp
```

Or connect over HTTP, with a token from Settings › Connections:

```bash
claude mcp add --transport http openboard http://YOUR-SERVER:8080/mcp --header "Authorization: Bearer TOKEN"
```

Agents can list, add, edit, move, and archive work items, and claim one so that two agents never take the
same. A token works as you, on your projects, but can't share projects or change accounts, and you can
revoke it at any time. The agents' guide is the first half of [AGENTS.md](AGENTS.md).

## Native apps

The macOS, Windows, and Linux apps are still here, in `mac/`, `windows/`, and `linux/`, as the original has
them. To install one, follow the original's instructions for
[macOS](https://github.com/igorsyrbu/openboard#macos),
[Windows](https://github.com/igorsyrbu/openboard#windows), or
[Linux](https://github.com/igorsyrbu/openboard#linux).

They keep their own board on that computer and **don't sync with the server**. You can
[bring that board over](web/README.md#bring-your-data-from-the-native-app) once. The web app leaves out
connectors and most keyboard shortcuts; [FEATURE_PARITY.md](FEATURE_PARITY.md) compares the native apps.

## How it's built

| Part | Where | Made with |
| --- | --- | --- |
| Page | `web/ui/` | Svelte 5, TypeScript |
| Server | `web/server/` | Rust, axum |
| `openboard-cli` | `web/cli/` | Rust |
| Core: models, rules, SQLite, export, agent tools | `core/` | Rust, shared with the native apps |

To work on it, see [web/README.md](web/README.md#working-on-it) and the second half of
[AGENTS.md](AGENTS.md), the map of the code and its rules.

## Credits

OpenBoard is made by [igorsyrbu](https://github.com/igorsyrbu) and its
[contributors](https://github.com/igorsyrbu/openboard/graphs/contributors). Anything about the native apps
or the core belongs in the [original project](https://github.com/igorsyrbu/openboard).

## License

[MIT](LICENSE)
