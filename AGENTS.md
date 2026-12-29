# Working with OpenBoard tasks

OpenBoard is a local project manager. You can read and change its work items with the `openboard`
command, or with its MCP server (`openboard mcp`). Both use the same rules as the app, every change
shows in the app within a second, and each edit is kept in the task's History.

## Names

- Projects have a key: `WEB`. Use it wherever a project is asked for (the name works too).
- Tasks have an id: `WEB-12` (project key, dash, number). Ids never change.
- Status is a lane. Use the lane name ("In Progress", "Review") or a status word:
  `backlog`, `todo`, `doing`, `done`. A project may have several lanes of one status.
- Labels and modules are named per project. Unknown names are refused with the list of real ones;
  run `openboard projects` to see them, or create them with `label-add` / `module-add` (`create_label` / `create_module`).
- Priority: `none`, `low`, `medium`, `high`, `urgent`. Type: `task`, `bug`, `feature`, `improvement`.
- Due dates are `YYYY-MM-DD`.

## Command

Every command prints JSON. Errors go to stderr with exit code 1 and say what to fix.

```
openboard projects                                  projects, keys, lanes, labels, modules
openboard repository WEB /absolute/path/to/repo     link local working tree (empty path unlinks)
openboard tasks WEB [--status doing] [--label Bug] [--module Launch] [--blocked] [--all] [--archived]
              [--agent claude] [--session working]
                                                    open work items in board order (--blocked shows only blocked items,
                                                    --all adds done, --archived lists the archived ones instead)
openboard next [WEB] [--label Bug] [--module Launch] top open To Do item by priority, due date, and position
openboard show WEB-12                               one item with notes, links, attachments, its 10 newest log entries,
                                                    and change history (each entry includes `actor`)
openboard search "header bug" [--limit 20]          search every project
openboard add WEB "Title" [--notes …] [--status todo] [--priority high] [--type bug]
              [--commit-id abc1234]
              [--due 2026-12-01] [--label Bug] [--label Design] [--module Launch] [--top]
openboard label-add WEB "Perf" [--color orange]     create a label in a project
openboard module-add WEB "Checkout" [--description …] create a module in a project
openboard label-edit WEB Bug [--name …] [--color …] rename or recolor a label
openboard module-edit WEB Launch [--name …] [--description …]
openboard project-add "Mobile App" [--key APP] [--icon …] [--color teal]
openboard project-edit WEB [--name …] [--key …] [--icon …] [--color …] [--notes …]
openboard lane-add WEB Review --status doing [--index N]
                                                    a board lane (todo, doing, done); N counts from
                                                    0 after the backlog
openboard lane-edit WEB Review [--name …] [--status …] [--index N]
                                                    tasks in it follow a new status
openboard edit WEB-12 [--title …] [--notes …] [--append-notes …] [--status doing]
              [--priority …] [--type …] [--due 2026-12-01 | --no-due]
              [--commit-id abc1234 | --no-commit-id]
              [--label …]… [--add-label …] [--remove-label …] [--module … | --no-module]
              [--agent-session blocked | working --agent claude --claim KEY]
openboard claim WEB-12 --agent claude [--force]     take it before you start: moves it to In Progress;
                                                    prints the claim KEY, yours alone
openboard release WEB-12 [--agent claude --claim KEY]
                                                    hand it back unfinished, for another agent
openboard move WEB-12 "In Progress"                 same as edit --status
openboard done WEB-12                               move to the Done lane
openboard archive WEB-12                            hide it from the board; kept, with its history
openboard restore WEB-12                            bring an archived item back to its lane
openboard history WEB-12 [--actor codex]            the item's History; each entry has a `change` id
openboard history WEB [--actor codex]               History of the project, its lanes, labels, modules
openboard restore-change t12                        set back the value that History entry set, as a
                                                    new edit (brings back an item deleted elsewhere)
openboard link WEB-12 blocks WEB-15                 link items (`blocks`, `relates`) or add `evidence` (<url-or-path>)
openboard unlink WEB-12 <link-id>                   remove a link by its id from `show`
openboard attach WEB-12 /path/to/file [--name …]    copy a local file (up to 100 MB) onto an item
openboard attachments WEB-12                        list an item's attachments with `path` and `exists`
openboard detach WEB-12 <attachment-id>             remove an attachment by its id from `show` or `attachments`
openboard log WEB-12 "Chose X because Y" [--file PATH]…
                                                    add a comment to the item's log, with copies of files
openboard logs WEB-12 [--actor claude] [--limit 20] the item's log, newest first, with each entry's files
openboard connect WEB-12 github "o/r#24" [--url …]  for connectors (command only): tie an item to one
                                                    outside item per connector (again moves it)
openboard connections [WEB-12] [--connector github] [--outside-id "o/r#24"]
                                                    outside links; with --outside-id, the item it's tied to
openboard connect-state WEB-12 github '{"title":"…"}'
                                                    what both sides last agreed on ('' clears)
openboard disconnect WEB-12 github                  untie it; nothing changes over there
openboard delete WEB-12 --yes                       delete for good (no undo); prefer archive
openboard export [FILE] [--project WEB]             all data, or one project, as an export file
                                                    (printed when there is no FILE)
openboard import FILE [--replace --yes]             add an export file's items (same ids are
                                                    overwritten); --replace deletes everything first;
                                                    attached files come back from `attachments/`
                                                    beside FILE or from the app's backups
openboard import-file WEB export.csv                import Jira CSV, Linear CSV, or GitHub gh JSON offline
openboard changes [--since SEQ] [--follow] [--skip-device ID] [--connector NAME]
                                                    every change after SEQ, one JSON line each
                                                    (--follow keeps printing new ones; leave out
                                                    what device ID made), for sync and connectors;
                                                    --connector starts at its saved position and
                                                    leaves out its own writes (OPENBOARD_ACTOR=NAME)
openboard connector-state github [--position SEQ] [--set KEY=VALUE]… [--unset KEY]… [--clear]
                                                    what a connector keeps on this device: its place
                                                    in the feed and small values (not synced or
                                                    exported); in a batch it saves with the writes
openboard apply < CHANGES                           apply change lines from another device: per
                                                    field the newest edit wins, older ones are kept
                                                    in History
openboard discard-changes --after SEQ               take back this device's own changes after SEQ
                                                    that were never sent (for sync connectors)
openboard batch < CALLS                             many calls, one transaction: JSON lines like
                                                    {"tool": "update_task", "args": {"id": "WEB-12", …}};
                                                    "$1.id" is call 1's answer's id; the first failure
                                                    saves nothing (no delete, detach, export, or import)
openboard connector list | show ID                  installed connectors, their settings and last run
openboard connector add FOLDER [--yes]              shows what it asks for; --yes adds it (an update
                                                    keeps its settings and secrets)
openboard connector set ID KEY [VALUE] [--project P] [--unset]
                                                    a setting; a secret is read from stdin
openboard connector enable|disable ID [--project P] turn it, or its work for a project, on or off
openboard connector every ID 10m|"0 9 * * 1-5"|default
                                                    run a scheduled connector less often, or at the
                                                    times of a cron line (local time)
openboard connector run ID [--check | --options NAME | --action ID [--input PATH]]
openboard connector log ID | remove ID --yes
openboard connector reset ID --yes                  back to just added: settings, secrets, schedule,
                                                    and what it keeps (`connector-state`) go; it's off
openboard connector serve                           run turned-on connectors by their mode until stopped
                                                    (when the app isn't open; one of the two at a time)
openboard mcp                                       run as an MCP server on stdin and stdout
```

A connector is a folder with `connector.json` and a program, kept beside the store (`Connectors/`).
When it runs, it gets `OPENBOARD` (this command), `OPENBOARD_STORE`, `OPENBOARD_CONNECTOR`, and
`OPENBOARD_ACTOR` set to its id, its settings as JSON on stdin, and may only make the calls its
permissions allow (`read`, `write-tasks`, `links`, `create`, `delete`, `apply`).

Notes are Markdown (headings, lists, `- [ ]` checklists, quotes, code, bold, italic, links); the app shows them formatted.

Attachments are local copies (up to 100 MB) stored in `attachments/` beside the database; `attachments` and `show` include each file's `path` and `exists` flag, and `detach` / `remove_attachment` refuse ids from another item.

Link each project to a local Git working tree in Project Settings or with `openboard repository`. Commit IDs resolve to a full commit hash and Git's exact committer timestamp (ISO 8601 with timezone). The timestamp is read-only; only its visibility changes. The UI shows seven characters and copies the full hash; agent output and exports retain the full hash. `--no-commit-id` unlinks the commit and clears its derived timestamp. Repository paths are machine-local and excluded from exports. Existing resolved commits remain readable when the repository is offline.

`--label` repeats; on `edit` it replaces all labels, while `--add-label` and `--remove-label`
change some. `--append-notes` adds a paragraph to the notes; prefer it to rewriting `--notes`.
Each change records an `actor` in History: set `OPENBOARD_ACTOR` on the CLI (defaults to `"cli"`),
while MCP records the client's `clientInfo.name` and app edits record `""`.

## MCP

Add it to Claude Code with `claude mcp add openboard -- openboard mcp`. Tools: `set_project_repository`, `list_projects`,
`list_tasks`, `next_task`, `get_task`, `search_tasks`, `create_task`, `create_tasks`, `create_label`, `create_module`,
`update_task`, `claim_task`, `release_task`, `archive_task`, `restore_task`, `link_task`, `unlink_task`,
`list_attachments`, `add_attachment`, `remove_attachment`, `add_log`, `get_log`, `get_history`, `restore_change`. They take the same fields as the command, in snake_case (`append_notes`,
`add_labels`, `include_done`, `archived`, `agent_session`, `blocked`). There is no delete tool: archive instead, which
the user can undo in the app. Export, import, connector links (`connect` and the rest), and creating or editing
projects and lanes (and editing labels and modules) are on the command only;
`get_task` shows an item's `outside_links`.

## Claiming work

When more than one agent works on a board, claim an item before you start, so no other agent takes
it. `claim_task` with your agent name (`claude`, `codex`; letters, digits, `.`, `-`, `_`) moves the
item to In Progress and marks it `working` for you; the board shows who holds it. The answer has a
`claim` key, given only to you: keep it for as long as you hold the item, and never use a key you
didn't get from your own claim. Another session with the same agent name has its own key, so it
can't take or change your claim. If another agent or session holds the item, the claim is refused:
pick another item. Set `agent_session` to `blocked` (with your `agent` and `claim`) when you're stuck
and keep the item; claiming it again with your `claim`, or setting `working`, goes on. When you
finish, move it to `done`, which ends the claim; to stop without finishing, `release_task` it with
your `agent` and `claim`. `force` takes over an item another agent or session left behind (a lost
key included); use it only when the user asks. To see what you hold, list your items with `agent`
and `session`.

## Logging your work

Each item has a log: comments by agents and people on how the work goes, so whoever follows it, or takes
it over, doesn't have to guess. History already records which fields changed; the log is for the rest. Add
an entry with `add_log`:

- when you start: your plan, in a sentence or two;
- at each decision: what you chose, why, and what you ruled out;
- when you're blocked: on what, and what would unblock you;
- when you finish: what you did and how you checked it.

Attach what shows it with `files` (a screenshot, a test run, a diff): paths on your own machine. Over
plain HTTP a server can't read those; its answer says how to send them. An entry is Markdown, up to 20,000
characters, but a short one gets read: put long output in a file. Entries stay as written, so to correct
one, add another. You don't need a claim to add one, for example to review what another agent did. Never
put passwords, keys, or tokens in the log. Before you go on with someone's work, read it with `get_log`.

## Good habits

- Read before you write: `show` the task, or `tasks` the lane, so you don't duplicate work.
- Keep titles short and put detail in notes: what the item is about. What you did goes in the log.
- Claim a task (or move it to `doing`) when you start it and move it to `done` when it's finished.
- The data is the user's own. To get rid of a duplicate or dropped item, archive it; delete only
  when the user asks.

## Where the data is

`~/Library/Application Support/OpenBoard/OpenBoard.sqlite` on a Mac, `~/.local/share/OpenBoard/OpenBoard.sqlite`
on Linux, and `%APPDATA%\OpenBoard\OpenBoard.sqlite` on Windows. Pass `--store <path>` or set
`OPENBOARD_STORE` to use another file, for example a copy in `/tmp` for trying things out.

<!-- The app's built-in guide (`openboard help`, the MCP server's instructions) ends above this line. -->

# Working on OpenBoard's code

For agents and people changing OpenBoard itself. This is the self-hosted web app, a fork of
[igorsyrbu/openboard](https://github.com/igorsyrbu/openboard). The original's macOS, Windows, and Linux
apps aren't here any more; they live on there.

## Layout

- `core/` Rust crate `openboard-core`: models, rules, SQLite (`rusqlite`, bundled except on macOS), JSON export and import. All logic and validation live here.
  - `src/store.rs` the `ProjectStore` object; task edits record a `TaskChange` each (the task's history). `src/db.rs` schema migrations and queries. `src/transfer.rs` export and import. `src/search.rs` the ⌘K search: every word must match somewhere (title, notes, id, labels, module, cycle, project), ranked, any script.
  - `src/agent.rs` what agents use: tools (`list_projects`, `list_tasks`, `get_task`, `search_tasks`, `create_task`, `update_task`, `claim_task`, `release_task`, `archive_task`, `restore_task`, `link_task`, `unlink_task`, the connector links for the command only (`connect_task`, `list_connections`, `set_connection_state`, `disconnect_task`, kept in `outside_link`; `get_task` shows them), `add_log`, `get_log`, `get_history`, `restore_change`, plus `delete_task` for the command only: agents archive instead) that take names people see (`WEB-12`, lane names, label names), the MCP handler, and the command-line parser. `src/bin/openboard.rs` is the `openboard` command (`openboard mcp` serves MCP on stdio). The first part of `AGENTS.md` (above its marker line) is the guide built into the binary (`openboard help`, MCP `instructions`), so keep it in step with the tools.
  - `src/ffi.rs` the store's methods by name, with JSON in and out (`{"ok":…}` or `{"error":{"kind","message"}}`): `ffi::call` is what the web server's `/api/call` runs. A new store method the page needs gets a case there and a Rust test. The C functions around it and the UniFFI annotations served the original's apps; they stay so that its changes to the core still merge.
- `web/` the web app ([web/README.md](web/README.md)), a Cargo workspace on the same core by path, plus the page. `Dockerfile` and `compose.yaml` at the root build and run it.
  - `web/server/` crate `openboard-web`, binary `openboard`: the server without arguments, the agent command with them. Accounts, tokens, invites, project members, and default labels live in `accounts.sqlite` beside the store (`accounts.rs`), never in the store. The core knows no people: every request goes through `Access` (`access.rs`), which traces ids back to their project. `permit` in `api.rs` refuses any core call it doesn't list, so a new store method needs a line there and a test in `tests.rs` that an outsider is refused. `/api/call` serves the page, `/api/tool` serves `openboard-cli`, `/mcp` serves agents; tokens never reach sharing or accounts (the `browser` routes in `main.rs`).
  - `web/cli/` crate `openboard-cli`: the core's command-line parser, with the calls sent to a server. It never opens a store. Files of this machine go up on their own: `attach`, `log --file`, and in `openboard-cli mcp` the `files` of `add_log`, which the server itself refuses, since a path there would be one of its own.
  - `web/ui/` Svelte 5 and TypeScript. State and every server call are in `src/lib/app.svelte.ts`; card dragging is in `drag.svelte.ts` (pointer events, touch included). `components/TaskPanel.svelte` is the open work item, with Details, Log, and History tabs.
  - Test against a store of your own (`OPENBOARD_STORE`, in `/tmp`): without it the server opens the real one. `openboard-cli` without both `OPENBOARD_SERVER` and `OPENBOARD_TOKEN` uses the person's saved sign-in, so for tests also point `XDG_CONFIG_HOME` (`APPDATA` on Windows) at an empty folder, as `web/cli/tests/cli.rs` does.
- `samples/sample-data.json` is an export file with test data (5 projects, cycles, modules, labels). A Rust test imports it, so keep it in step with the export format.
- Agent claims: a task's `agent` and `agent_session` (`working`, `blocked`, `idle`, or empty) change only through `claim_task`, `release_task`, and `set_agent_session` in `store.rs`, which take an expected owner (agent name and claim key) and check it inside the transaction. The claim key (`agent_claim`, made by `claim_task` and cleared when the claim ends) tells apart two sessions with one agent name; only the `claim_task` answer shows it, and it is never exported or sent over the C ABI. Every agent is its own process with its own connection, so the store opens its connection with `BEGIN IMMEDIATE` as the default: a write transaction takes the file's write lock before it reads, and a store method that changes tasks, lanes, or their order reads what it changes inside its transaction. `upsert_task` leaves both columns alone on an existing row, so a save from an older copy can't undo a claim. Every path that finishes or archives a task (moves, lane retypes and deletes, archive) ends its claim through `end_claim_if_finished`. Import keeps a claim live in the store, brings a file's held claims in as `idle`, and drops invalid names. The apps show who holds an item and can release it (naming the agent they show); they never claim.
- Logs: `task_log` holds an item's comments, and `attachment.log_id` says which entry a file came with, so storage, downloads, backups, and access checks are the attachments' own. Entries are never edited. Agents can't delete one, or take a file out of one (`remove_attachment` refuses); a person can in the web app (`delete_log_entry`), and History then says whose entry it was, not what it said. The files of an entry arrive after it over HTTP (`&log=ENTRY` on the upload), and only from the person who wrote it (`tools::wrote`). Like attachments, logs are in exports but not in the change feed, so sync doesn't carry them.
- Lanes: every project has one Backlog lane plus board lanes typed To Do, In Progress, or Done. A task's status is always its lane's type; Rust keeps them in sync.
- `site/` the website: one landing page (`index.html`, `styles.css`, `main.js`, and `theme.js`, a working copy of the theme editor that recolors a small window), plain HTML/CSS/JS with no build step, showing the app's light look. `site/shared/` holds `facts.js` (the numbers and links), `clips/` (videos), `shots/`, and `icons/`. Downloads link to `releases/latest/download/OpenBoard.dmg`.

## Toolchain

- Rust 1.91 or later, and Node 24 for the page. Run cargo from inside `core/` or `web/`: each has its own lock file and settings.

## Build and check

- Rust tests: `cd core && cargo test`. Every rule gets a test here first. The core is formatted with `cargo fmt` (`core/rustfmt.toml`) and has no clippy warnings; CI checks both (`cargo clippy --all-targets -- -D warnings`).
- Web: `npm run check`, `npm test`, and `npm run build` in `web/ui`; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo build && cargo test` in `web` (the client's tests start the built server).
- CI is one workflow per part, each started only by the paths it builds from (`paths:` on push to `main` and on pull requests; any of them can also be run by hand). `core.yml` (Core: fmt, clippy, tests on Linux) runs for `core/**`, `samples/**`, and `AGENTS.md`, which the core reads with `include_str!`. `web.yml` (Web: the page's types, tests, and build; the server's and client's fmt, clippy, and tests; the Docker image) runs for `web/**`, `core/**`, `AGENTS.md`, and the Docker files. Each also runs when its own file changes, and a newer push to the same branch cancels its older run. When a build starts reading a file outside these paths (an `include_bytes!`, a `../` in a project file), add that path to its workflow, or a change there ships untested.
- The `openboard` command (`core/src/cli.rs`) writes the real store by default; test it with `--store` on a copy in `/tmp` (copy the `-wal` file too). Archived tasks (`archived_at`) are left out of `tasks`, search, and the board; `archived_tasks` lists them.
- After every UI change, look at the page in light and dark, and at phone width.

## Rules

- New fields get a migration appended to `MIGRATIONS` in `db.rs` with a default value, so existing data keeps loading. Bump the export `VERSION` in `transfer.rs` when the file shape changes, and keep importing older versions.
- Append to `MIGRATIONS`, and write each so that it can run twice (`IF NOT EXISTS`, `add_column`): the original adds its own at the same places in the list, and a merge moves ours.
- Keep it lean: no saved views, docs pages, or analytics dashboards.
