[KOVAN](../README.md) / [Documentation](../README.md#documentation) · [Türkçe](tr/cli.md)

# CLI reference

This page covers every verb that `kovan --help` lists for 0.9.0-alpha.26, the subcommand help screens (`kovan flow --help`, `kovan inbox --help`, `kovan review --help`) and the internal verbs KOVAN starts for itself. Field-by-field JSON schemas are in [json-api.md](json-api.md). How the processes fit together is in [architecture.md](architecture.md).

Notation: brackets mark optional parts and `A | B` means one of the two. Uppercase words are placeholders. `%ID` is a tmux pane ID such as `%5`.

<!-- Dispatcher: src/mux.rs:773-987. Top-level help text: src/mux.rs:25-61. -->

## Global form

For a read-only provider snapshot, pipe `claude agents --json` to
`kovan observe claude`, or send one App Server notification to
`kovan observe codex`. Add `--v2` before the provider for a normalized view.
`kovan observe --catalog` lists public states and their evidence requirements.
`kovan observe --replay claude|codex` checks one caller-correlated event history.
`kovan observe --timeline SOURCE` reads ordered samples for one subject. Sources
are `kovan`, `herdr`, `orca`, `ruflo`, `ruflo-task` and `t3`.
See the [twenty-label trigger map and replay example](agent-state-v2.md).

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] VERB [ARGS...]
```

The order is fixed: the server selector comes first, then `-t`, then the verb. An option placed anywhere else is read as an ordinary argument and usually ends in the usage error.

| Option | Meaning |
| --- | --- |
| `-L NAME` | Use the named tmux server `NAME` through KOVAN's bundled tmux core. |
| `-S SOCKET` | Use the tmux server at socket path `SOCKET`. The path must be absolute, its directory must belong to you without group or other write access, and an existing socket must be owned by you. A path that does not exist yet is accepted (first start, offline `history`). |
| `-t SESSION` | Select one session by its exact name. Accepted before `list`, `preview`, `open`, `next`, `desk`, `board`, `task`, `lane`, `wait`, `inbox`, `handoff`, `accept`, `cancel`, `restore`, `save-workspace` and `history`. |

Session names, host labels, project names, worker names, skills, task IDs and request IDs share one rule: 1–48 ASCII letters, digits, `_` or `-`, not starting with `-`. <!-- src/mux.rs:398-410 -->

How `-t` is resolved: for `wait` and `history` KOVAN targets the exact name (`=NAME:`) without a lookup. For every other verb it lists the sessions on the selected server and fails with `target session not found` when no session has that exact name. <!-- src/mux.rs:822-837 -->

Without `-L` or `-S`, a command run inside tmux anchors to the calling pane (`$TMUX_PANE`). Outside tmux it talks to the tmux core's default server. <!-- src/mux.rs:779-787 -->

KOVAN never looks up `tmux` on `PATH`. Every query runs the core with `-u`, so tmux output is UTF-8 regardless of the locale. It runs the tmux core installed beside the executable (`../lib/kovan/tmux` for an installed `bin/kovan`, otherwise `core/tmux` next to or above the executable). A version that came by [`kovan update`](#update) has its own, `../lib/kovan/tmux-VERSION`. If that one is missing, KOVAN says so and takes no other in its place. <!-- src/main.rs:19-38 -->

### Exit status

| Status | Meaning |
| ---: | --- |
| 0 | Success. |
| 1 | Any error. The message goes to stderr as `kovan: MESSAGE`. An unknown verb is named, with the nearest one if there is one. A wrong argument shape prints the usage of that verb. Neither prints the whole help. <!-- src/main.rs:11-16, src/mux.rs:984 --> |
| 124 | `wait` and `launch --wait`: the time budget ran out before a requested state was observed. <!-- src/mux/wait.rs:269 --> |

Some commands print a complete report *and then* exit 1 to signal that the report is partial: `inbox` (incomplete), `machines` (a machine unavailable) and `fleet` (an incomplete snapshot). Always read the exit status before trusting the payload.

Every tmux query has a deadline of 3 seconds. It is 10 in a command that makes something, such as `start`, `launch` or `task`, and in `list`, `inbox`, `checkpoints` and `board --print` when standard error is a terminal, so a person waits and a script hears early. The screen of an agent is given 3 in each case. Behind it the command fails with `the tmux server did not answer in time`. <!-- src/mux.rs:95-149 -->

## Command index

| Verb | Purpose | Machine-readable output |
| --- | --- | --- |
| *(none)* | Home outside tmux, sidebar inside tmux | — |
| `home` | Workspace picker | `home --groups FILE --json` |
| `desk` | Monitor without attaching. Use `--interactive` on personal servers for a live terminal | — |
| `desk --clients` | How many terminals are attached to one server now | — |
| `desk --machines` | Rail across configured machines | — |
| `start`, `demo` | Create or resume a managed session | — |
| `open`, `next` | Add a sidebar, focus the next pane needing attention | — |
| `list` | Panes of one session | always JSON |
| `snapshot` | Identity, state, reason and read time of every pane of a server | always JSON |
| `timeline` | What one agent did since it began, from its own hooks | always JSON |
| `question` | What one agent asks right now, as it stands on its screen | always JSON |
| `preview` | Read the end of one pane | `--json` required |
| `classify` | Classify a screen read from stdin, or take the question from it | always JSON |
| `report` | Publish a 30-second status for the calling pane | — |
| `board`, `task`, `lane` | Local task board and pane metadata | — |
| `wait` | Wait for a pane state | `--json` |
| `inbox` | Attention items and pending handoffs (`--stale` for handoffs pending four hours or more) | `--json` |
| `handoff`, `accept`, `cancel`, `restore`, `history` | Local handoff journal | `--json` |
| `fleet` | Combine saved inbox snapshots | text or `--html` |
| `machines`, `roster` | Live inventory of configured machines, optional roster (`--local` adds unregistered local agent windows) | `--json` |
| `transfer` | Propose a task across machines | always JSON |
| `flow` | Personal task queue | JSON (except `desk`, `watch`, `serve`) |
| `review`, `browse`, `remote` | Optional git/GitHub, WebKit and SSH helpers | — |
| `worktrees` | [Worktrees](worktrees.md): list them, take one away | `--json` |
| `modules` | Which modules you have added, and whether each answers | `--json` required |
| `settings` | What KOVAN may do, and who decides it | `--json` |
| `update` | The newest signed release for this installation, and the way back | — |
| `--version`, `-V`, `--help`, `-h`, `help` | Version and help | — |
| `COMMAND --help`, `COMMAND -h` | That command's usage lines from the global help, exit 0. `demo`, `inbox`, `flow`, `machines`, `review` and `doctor` print their own help | — |

---

## Sessions and navigation

### `kovan` (no verb)

```text
kovan
kovan -L NAME | -S SOCKET
```

- Inside tmux (with `$TMUX_PANE` set and no `-L`/`-S`): same as `open`.
- Outside tmux, no server option: same as `home`.
- With `-L` or `-S` and no verb: same as `start` (session `main`, attached).

<!-- src/mux.rs:842-843, 873 -->

Example: `kovan`

### `home`

```text
kovan home
kovan [-L NAME | -S SOCKET] home --groups FILE [--json]
```

An interactive picker of local sessions and panes with previews. Home opens a monitor for shared servers at any width. The `kovan` and `kovan-demo` servers open directly for typing unless an activity feed manages their socket.

`--groups FILE` is a TOML file of at most 256 KiB:

```toml
[[group]]
name = "Docs"          # distinct, non-empty, no control characters
session = "studio"     # exact tmux session name
windows = ["docs"]     # optional; window names in display order
```

Panes not claimed by a group are listed afterwards under their session name. <!-- src/mux/home.rs:1053-1141 -->

`--json` prints the grouped inventory once and exits: an array of `{group, session, panes, unavailable}` where each pane uses the `list` schema. The flag must come last.

Example: `kovan home --groups workspaces.toml --json`

### `desk`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] desk [--groups FILE]
kovan [-L NAME | -S SOCKET] [-t SESSION] desk --interactive [--groups FILE]
kovan -S SOCKET desk --groups FILE --monitor
```

Run outside tmux. The default source is the `default` server. With `-t`, the chosen session supplies the starting pane for interactive mode.

- **Default monitor.** No client attaches to the source. Search with **/** and exit with **q**. **Enter** never sends input.
- **Interactive layout.** Allow at least 60 columns. **F9** focuses the rail and **F10** returns to the terminal.
- **`--interactive`** shows the chosen pane. Press **F9** then **w** to attach its whole window with `ignore-size`, or to return to the pane. It is refused with `Managed desks are read-only. Use the authorized input client.` when an [activity feed](#activity-and-the-read-only-desk) manages the source socket. Use it only on a personal server.
- **`--monitor`** needs `-S` and `--groups`, and always shows only the rail. It never attaches, needs no 60 columns and takes no desk lock.

One desk per tmux server and user: a lock directory `$XDG_RUNTIME_DIR/kovan/desk-PID` (or `~/.cache/kovan/desk-PID`, where PID is the source server's PID) is held while a desk runs. A second desk fails with `A KOVAN desk is already open for this server`. <!-- src/mux/home/desk.rs:27-60, 87-120 -->

**Window title.** The interactive and operator layouts set the terminal's window title to `KOVAN • Desk — GROUP / PANE`, naming the pane shown on the right. It follows the open pane. In whole-window mode it follows switches of the source client. Group and pane names are reduced to printable text and to 40 characters each. The pane's own title is never passed through. The title the terminal had before is restored when the desk closes, on terminals with a title stack. The rail-only monitor sets no title.

**`KOVAN_DESK_TITLE`.** The part before ` — ` is a stable prefix, `KOVAN • Desk` by default. Set the environment variable `KOVAN_DESK_TITLE` for the `kovan desk` process to use another prefix, in both the interactive and the operator layout. The value is reduced to printable text and to 40 characters. An empty value means the default.

A desk replaces the title its launcher gave the window, for example with `gnome-terminal --title`. A launcher that finds an open desk by window title, to raise it instead of starting a second one, must therefore pass the text it matches as `KOVAN_DESK_TITLE`. Otherwise the window is renamed to `KOVAN • Desk — …`, the match fails and a second launch is attempted. Match the prefix only, since the pane part changes.

This raises the open desk, or starts one under the same name:

```sh
wmctrl -a 'KOVAN • Teams' ||
    gnome-terminal --title='KOVAN • Teams' -- env KOVAN_DESK_TITLE='KOVAN • Teams' \
        kovan -S /absolute/path/to/your/socket desk --operator --groups teams.toml
```

Errors: `Run desk from a regular terminal outside tmux`, `Widen terminal to 60 columns for desk`, `No live pane. Start a shell first.`, `Exit copy mode first`, `A KOVAN desk is already open for this server`, `Managed desks are read-only. Use the authorized input client.`

Example: `kovan -L kovan -t studio desk --groups workspaces.toml`

### `desk --clients`

```text
kovan -S SOCKET desk --clients
kovan -L NAME desk --clients
```

Counts the terminals that are attached to one tmux server at this moment, in all its sessions and also those that only look. KOVAN's own readers are not counted. Name the server; without `-S` or `-L` the command refuses. The first line names the server and the time, the second is the answer:

| Answer | What it means | Exit |
| --- | --- | --- |
| `No terminal clients attached.` | The server answered, and no terminal is attached at this moment. Programs can still be running there | 0 |
| `1 terminal client attached.` · `3 terminal clients attached.` | So many terminals, and not so many people | 0 |
| `No server found at this address. Check the server name or socket path.` | Nothing answers at this name or path | 1 |
| `Could not confirm the number of attached terminal clients.` | The server did not answer to the end. The number is not known. Do not take it for zero. Try again | 1 |

**A zero does not say that nobody can type there.** The view of a single pane is not counted; it asks for the right before each key. Nor is a terminal that somebody has suspended; it can come back.

Another error, for example for a file that is no socket, also ends with 1 and gives no number. A terminal can come or go a moment later.

Example: `kovan -L kovan desk --clients`

### `desk --machines`

```text
kovan desk --machines FILE [--mesh]
```

One rail across the hosts in a [machines file](#machines). Run outside tmux without `-L`, `-S` or `-t` in a terminal at least 60 columns wide. `--mesh` appends the read-only [roster](#roster). Each `[[machine]]` entry defaults to monitoring. Set `input = true` only for a personal endpoint where you intend to type. Managed endpoints always refuse interactive joins.

Example: `kovan desk --machines machines.toml --mesh`

### `start`

To start an agent use `kovan launch AGENT DIR [TASK] [--session NAME]` outside tmux. Choose `shell`, `codex` or `claude`. Press Enter at the preview to create a new session. With `--wait` it also says [whether the agent has begun](workspace-recovery.md#know-whether-the-agent-has-begun). With `--worktree [NAME]` the agent gets [a folder and a branch of its own](worktrees.md). To save an existing session use `kovan -L SERVER -t SESSION save-workspace NAME`. Rebuild it using `kovan -L SERVER recover-workspace NAME NEW_SESSION`. Both workspace commands also accept `-S SOCKET` instead of `-L SERVER`. See [launch and recovery limits](workspace-recovery.md).

```text
kovan [-L NAME | -S SOCKET] start [--detach] [NAME]
```

Creates or resumes session `NAME` (default `main`) and opens a sidebar in its first window.

- Without a server option the session lives on the dedicated `kovan` server, started with an empty configuration (`-f /dev/null`). With `-L` or `-S` it uses that server and its normal configuration. <!-- src/mux.rs:852-869 -->
- Refused inside tmux unless a server option is given (`already inside tmux; use kovan open in this window`).
- Without `--detach` both stdin and stdout must be terminals. KOVAN then attaches to the session.
- When the last server has gone and the layout of `NAME` was kept, it [offers to bring it back](workspace-recovery.md#after-a-crash) first.
- While the current window has a sidebar, the session's status bar names the keys that lead into it, `Ctrl-b ←  Sidebar`. It shows `kovan open  Sidebar` while the window has none, whether it was closed or its pane was killed. The hint disappears when a sidebar is back. Resuming with `kovan start NAME` reopens the sidebar in the current window. It renews the line of an older session only when that is still one that KOVAN wrote itself. A `status-right-length` you changed is kept. The hint is then added only if that length is at least 48 cells. A sidebar pane that is dead but still on screen does not count as a sidebar.
- A name already used by a session that KOVAN did not create fails with `name already in use by an unmanaged session`. Resuming a managed session whose panes have all exited adds a new shell pane. <!-- src/mux.rs:839-1091 -->

Output with `--detach`: `KOVAN session NAME ready`.

Example: `kovan start --detach studio`

### `demo`

```text
kovan demo [--detach]
kovan demo --help
```

Starts or repairs the offline demo session `demo` on the `kovan-demo` server: three example panes (`design-system`, `api-tests`, `release-notes`) with a sidebar in each window. No network access and no agent is started. <!-- src/mux.rs:880-881, src/mux/lifecycle.rs:8-12 -->

Example: `kovan demo --detach`

### `open`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] open
```

Adds a sidebar to the left of the current (or targeted) window unless one is already there. Outside tmux, either pass `-t` or use a server holding exactly one session. Otherwise it fails with `use -t SESSION or run kovan open inside tmux`. Concurrent launches are serialized by a lock under `$XDG_RUNTIME_DIR/kovan` (or `~/.cache/kovan`), with a 4-second wait. <!-- src/mux.rs:395-516 -->

A closed sidebar is not reopened automatically. Closing it with **q** or **Esc** shows `Sidebar closed. Run kovan open to bring it back` in the tmux message line of an attached client. A sidebar pane killed from outside cannot show that message. Sessions made by `kovan start` keep a status bar hint instead.

Example: `kovan -L kovan -t studio open`

### `next`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] next
```

Focuses the next pane after the active one that is `blocked`. If there is none, it focuses the next pane that is `done`. Otherwise it prints `No other pane needs attention.` and exits 0. Focusing changes the selected pane and window. It never types into a pane. <!-- src/mux.rs:526-537 -->

Example: `kovan next`

### `list`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] list
```

Prints the non-sidebar panes of one session as one JSON array (there is no `--json` flag). Each element: `id`, `name`, `window`, `agent`, `kind`, `state`, `detail`, `active`, `task`, `lane`, plus the activity fields `pane_state`, `codename`, `job_count`, `activity_status`, `activity_observed_at`, `state_source` and `state_reason`. See [json-api.md](json-api.md#list) and [Activity and the read-only desk](#activity-and-the-read-only-desk). <!-- src/mux.rs:102-137 (Kind, Pane), 575-649 (classify_entry), 1111 (list) -->

```sh
$ kovan -L kovan -t studio list
[{"pane_state":"unknown","codename":null,"job_count":null,"activity_status":"disabled","activity_observed_at":null,"state_source":"pane","state_reason":"terminal process","id":"%0","name":"bash %0","window":"0 work","agent":null,"kind":"terminal","state":"unknown","detail":"terminal process","active":true,"task":"","lane":""}]
```

### `snapshot`

```text
kovan [-L NAME | -S SOCKET] snapshot [--names] [--clients] [--views] [--operator] [--follow]
```

When available, the optional `host` field helps distinguish machines across connections and server restarts. Operator snapshots include the same hint, even for a grant limited to one session. A missing field means the host is unknown for this reading. It does not indicate a change of machine. Clones can share the KOVAN-specific hint and a remote endpoint can lie. Continue checking SSH host keys.

Prints one versioned JSON object for the whole server, for a client that draws agent states beside live terminals. Each pane carries its full identity (server, session, window, pane, and the process of the agent), its state with the reason, the time of the read and the age of the evidence, all from one pass. It changes nothing. `--names` adds the session, window and pane labels, which can hold any text, the last part of the folder of each pane and the name of the program in front; a task title, report text, screen line, whole path or the words of a command are never in it. The output is always JSON, `--json` is accepted. It does not take `-t SESSION`. A failure exits 1 without JSON. [Fields](json-api.md#snapshot) <!-- src/mux/snapshot.rs -->

Use `--clients` to look up the current pane of an attached terminal by its local tmux client PID. If the client has no matching row, withhold the state until the next successful match. This option does not enable names or authorize input.

Use `--operator` where an [operator grant](machines.md#an-operator-desk-across-two-hosts) limits what a person may see. Only the panes and clients of the granted sessions are in the document, as in `operator-inventory`. Without a readable private grant for this very socket the command exits 1 and prints nothing.

### `timeline`

```text
kovan [-L NAME | -S SOCKET] timeline PIN
```

Prints what one agent did since it began, as segments with a state, a start and an end. It needs the [hooks](live-events.md#switch-it-on) of the agent. Without them the whole time is one segment `unknown`. `PIN` is `SERVER.STARTED.SESSION.WINDOW.PANE.PID`, from the `pin` of [`snapshot`](#snapshot). [Fields](json-api.md#timeline) <!-- src/mux/timeline.rs -->

### `question`

```text
kovan [-L NAME | -S SOCKET] question PIN
```

Prints the question that Claude Code or Codex shows right now: a permission, a choice or a question at the start, with its command and its choices. It needs no hooks, reads only and has no way to answer. `PIN` is the same as for [`timeline`](#timeline). Copy mode, a scrolled agent, a screen that could not be read and a pane without a known agent are exit 1 without JSON, because a question can wait there. [Fields and limits](json-api.md#question) <!-- src/mux/question.rs -->

### `find`

```text
kovan [-L NAME | -S SOCKET] find PIN [--follow-pane] [--operator]
```

A page that shows everything the pane has written and searches in it. It needs a terminal. `PIN` is the same as for [`timeline`](#timeline). It asks tmux for the lines and sends no key to the pane. Without `--follow-pane` it stops reading when another program runs in the pane. The rules of a [view of its own](machines.md) hold: one work pane in the window, no copy mode, no `synchronize-panes`. On a managed server it needs `--operator` and a grant that names the session, as [`machine-join`](machines.md) does. [Its keys](wiki/find.md) <!-- src/mux/find.rs -->

### `name`

```text
kovan [-L NAME | -S SOCKET] name PIN TEXT [--operator]
kovan [-L NAME | -S SOCKET] name PIN --clear [--operator]
kovan [-L NAME | -S SOCKET] name PIN --input BYTES [--operator]
```

Gives one pane a name of your own, so that six agents in one folder are not six times the same word. The sidebar, the desk, [`list`](#list) and `snapshot --names` show it. `PIN` is the same as for [`timeline`](#timeline). The name is the pane option `@kovan-name` on the tmux server: it goes with its pane, and the program there hears nothing of it. It has at most 64 letters, no control characters, none that changes the direction of the line, and does not end in `;`. What cannot be a name is refused with exit 1 and the reason, and the name of before stays. With `--input` the text comes through standard input and not as a word, so it stands in no list of processes and passes a shell on the way unread; `BYTES` is its length, 1 to 256. When one byte is missing or too many, or when the input has no end within 5 seconds, nothing is changed: a connection that breaks gives no half a name. A pane that has gone, or in which another process was started, is refused as well. On a managed server it needs `--operator` and a grant with `keyboard = true` that names the session, as [`machine-join`](machines.md) does. <!-- src/mux/name.rs -->

### `say`

```sh
kovan say PIN --agent PID.STARTED --input BYTES [--look] [--operator]
```

Sends one text to one agent. Until it is sure of the agent, it types nothing. Behind the first byte it never tries again, and it says what it knows and what it does not. It is meant for a program that has a person before it, and `kovan --help` does not list it yet. PIN and the agent's own process come from [`snapshot`](#snapshot). The text stands on the input: one line, at most 800 letters. They are counted as Claude Code counts them (UTF-16), so an emoji is two or more. A text that begins with `/`, `!`, `#`, `&` or `?` is refused, and one whose last word begins with `@` or `$` or ends in a backslash: an agent would take it for a command, a choice or a new line.

KOVAN looks at the agent twice, 1.5 seconds apart. When it rests both times with an empty box, `{"said":"ready","go":"WORD"}` comes, and within one second the line `go WORD MS` has to follow on the input. WORD is new each time. MS is the time that the caller has measured for the way there and back, and up to two seconds of it count on top. The text goes in as one paste. The Enter goes only when just this text has stood in the box for a moment. tmux takes each of the two only while the pane has written nothing since KOVAN has looked at it.

| Answer | What it means |
| --- | --- |
| `{"said":"sent"}` | The text stood in the box, the Enter went, and the box is empty again |
| `{"said":"not_sent","why":...}` | Not one byte was typed. `why` is `gone`, `not_allowed`, `other_send`, `late`, `closed`, `scrolled`, `asks`, `works`, `mode`, `no_box`, `text` or `no_room` for the agent, and `nothing`, `lines`, `signs`, `long`, `command`, `list` or `backslash` for the text |
| `{"said":"unknown","typed":"text"}` | The text may stand in the box, and no Enter went. Look at it before you type there |
| `{"said":"unknown","typed":"all"}` | The Enter went or may have gone, and nobody can say what became of it. Look before you send again |

When the connection ends behind `go` without an answer, read it as `"typed":"all"`. With `--look` it only looks: it answers `ready` or `not_sent`, waits for no `go` and types nothing.

It knows the boxes of Claude Code and Codex. An agent behind a program that shows another terminal, such as ssh, docker, sudo or tmux, gets nothing from here, also when the pane bears its label: the answer is `gone`. On another computer the KOVAN over there writes to it. What it cannot see: a question that the agent opens in the moment between KOVAN's last look and the Enter, and a letter that somebody types in that moment. A key that has changed nothing on the screen, or that is still on its way from a far window, is not seen at all. Nor does it see the NORMAL mode of vim keys in Claude Code: a text went in whole there in both of our trials, and we do not promise it. When the agent ends in the middle of the paste, a shell behind it can be left with a part of the line, without an Enter. An agent that draws by itself every second is never written to.

### `preview`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] preview %ID --json [--lines N]
```

Use a pane ID from [list](#list). Read up to 40 logical lines by default, or
set `--lines` to an integer from 1 to 500. The preview can include scrollback
and sensitive terminal output. It leaves focus and copy mode unchanged and
sends no keys. A missing pane, sidebar or pane outside the selected session
returns exit 1 without JSON. See [the JSON fields](json-api.md#preview).

### `classify`

```text
kovan classify --agent NAME [--title TITLE]
kovan classify --agent NAME --question
```

Reads a visible screen (UTF-8, at most 1 MiB) from stdin and prints `{"state": ..., "detail": ...}` using the bundled detection rules. `NAME` is an agent name or alias such as `claude`, `codex` or `gemini`. An unknown agent gives `unknown`/`unknown_agent`. The option order is fixed. <!-- src/mux.rs:919-928 -->

```sh
$ printf 'Allow command?\n' | kovan classify --agent codex
{"detail":"live_strong_blocker","state":"blocked"}
```

With `--question` it prints the [question](json-api.md#question) on that screen, or `null`. An unknown agent, and a screen that shows an older part of the conversation, are exit 1. For Claude Code the screen can hold the attributes of `tmux capture-pane -e`.

### `report`

```text
kovan report AGENT STATE
kovan report clear
```

Run inside the pane being reported, without `-L`/`-S` (otherwise: `run this command in the relevant tmux pane`). `AGENT` must be a recognized agent name. `STATE` is `working`, `blocked`, `idle` or `done`. The report is stored on the pane as `@kovan-report` = `UNIX_MS/AGENT/STATE` and is honoured for 30 seconds. `clear` removes it. A report of `idle` or `done` does not speak for the input box: while a line that nobody has sent stands there, the state is `unknown` with the reason `composer_has_text`, as without a report. When the screen cannot be read in that moment, it is `unknown` as well. <!-- src/mux/lifecycle.rs:21-84 -->

Example: `kovan report codex blocked`

### `hook`

```text
kovan hook claude|codex
kovan hook --print claude|codex
```

The first form is called by a hook of the agent, inside its pane. It reads one hook document (JSON, at most 4 MiB) from stdin and updates one record on the pane, `@kovan-hook`. The record holds numbers and fixed words: no prompt, answer, tool name, path or provider ID. An agent waits for its hooks, so the command prints nothing, ends after 200 ms at the latest and exits 0 for each document, also for one it does not know. It records nothing when the agent process of the pane is not one of its own ancestors. <!-- src/mux/hook.rs -->

`--print` shows the settings a person would add. It writes nothing. `snapshot` joins the record with the screen. [Live events](live-events.md) has the rules, the mapping and what was measured.

## Task board

### `board`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] board [--print]
```

Interactive board with lanes todo, doing, review and done. Keys: arrows or **h**/**j**/**k**/**l** to select, **Enter** to focus the pane, **1**–**4** to pin a lane, **0** to return to automatic, **r** to refresh, **q** or **Esc** to quit. `--print`, or a non-terminal stdin or stdout, prints a plain-text summary instead. Automatic lanes: working → doing, blocked or down → review, done → done, everything else → todo. <!-- src/mux/tasks.rs:200-291, src/board.rs:79-102, 505-530 -->

Example: `kovan board --print`

### `task`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] task %ID TITLE
kovan [-L NAME | -S SOCKET] [-t SESSION] task --clear %ID
```

Sets or removes the pane option `@kovan-task` on a live pane of the session. `TITLE`: 1–120 characters, no control characters. Surrounding whitespace is trimmed. <!-- src/mux/tasks.rs:241-272 -->

Example: `kovan task %3 "Check the install guide"`

### `lane`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] lane %ID todo|doing|review|done|auto
```

Pins the board lane (`@kovan-lane`). `auto` removes the pin. <!-- src/mux/tasks.rs:274-279 -->

Example: `kovan lane %3 review`

## Waiting and attention

### `wait`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] wait %ID --until STATE[,STATE...] [--timeout-ms N] [--json]
```

Polls one pane every 100 ms until its state is one of the listed states. The flags after `%ID` may come in any order, but each only once. <!-- src/mux/wait.rs:8, 22-77 -->

| Option | Meaning |
| --- | --- |
| `--until` | Required. Distinct comma-separated states from `idle`, `working`, `background`, `waiting`, `paused`, `blocked`, `done`, `down`, `unknown`. |
| `--timeout-ms N` | Budget in milliseconds, digits only, default 30000. `0` times out immediately. |
| `--json` | Print a JSON object instead of text. |

Home and the text output of `inbox` and `wait` display `NEEDS YOU` for `blocked` and `STANDBY` for `idle` (Turkish: `SİZİ BEKLİYOR` and `HAZIR`). A `blocked` pane reads `APPROVAL` (`ONAY BEKLİYOR`) only when the rule that found the question knows it as a permission. Today these are two rules for Claude Code. This includes the last observation in a timeout. Use the original state names for searches, `--until` and JSON. For automation use `--json`. Exit codes are unchanged.

The wait is pinned to the pane's server (PID, start time, session creation time), session, window, pane PID and, on Linux, the process start time. If the pane is replaced, respawned or moved, the wait fails with exit 1. A pane that exits while being watched counts as `down`. A match is confirmed by a second read before it is reported: the pane must keep the same identity, command, mode, title, window name, session name and output generation, and classify to the same state again. Changes shorter than a poll can be missed.

The state is the combined state described in [Activity and the read-only desk](#activity-and-the-read-only-desk), so an active background job can make an idle-looking pane `working`, and an idle pane whose activity evidence is missing or stale reads `unknown`. An explicit `--until unknown` can match a live pane whose state cannot be confirmed. A failed capture (`snapshot unavailable`) never matches, not even `--until unknown`: the wait keeps polling and, at the deadline, reports that detail. Never treat an `unknown` match as permission to dispatch work. <!-- src/mux/wait.rs:79-238 -->

Scope: with `-t`, that session. Inside tmux without options, the calling pane's session. Otherwise, every session on the server.

| Exit | Output |
| ---: | --- |
| 0 | Text `%ID STATE` on stdout, or the JSON object. |
| 124 | Text `%ID timed out (last observation: STATE)` on stderr, with `, DETAIL` when the pane reported one, or the JSON object on stdout. |
| 1 | Bad arguments, missing pane, sidebar pane, replaced target. No JSON. |

```sh
$ kovan -L kovan -t studio wait %0 --until idle --timeout-ms 300 --json
{"detail":"terminal process","elapsed_ms":300,"id":"%0","matched":false,"state":"unknown","timed_out":true}
$ echo $?
124
```

### `inbox`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] inbox [--all] [--stale] [--json]
kovan inbox --help
```

`kovan inbox --help` prints:

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] inbox [--json] [--all]
Show blocked panes, exited panes, pending handoffs and completed work.
Use --all for every session on this socket, or -t SESSION for one session.
Reading this report leaves focus, tasks and handoff acknowledgements unchanged.
```

The inbox lists blocked panes first, followed by down panes, handoffs, then completed work, failed turns and unsent input. Within each group it orders items by session and ID. It never includes the draft text, private notes or classification details. `--all` covers every session on the server and cannot be combined with `-t`. Each flag may appear once, in any order. <!-- src/mux/inbox.rs:7-10, 112-215, 319-361 -->

Every handoff carries its age (`age_ms`, from creation to capture) and `needs_review`. A `pending` handoff needs review after four hours. An `assigning`, `expired` or `orphaned` handoff needs review immediately. `--stale` keeps only handoffs that need review and drops pane items while preserving the working, idle and unknown counts. It never cancels, accepts or deletes a request. Export without `--stale` for Fleet. <!-- src/mux/inbox.rs:156-223, 236-252, 324-370 -->

Exit 0 when complete. When a session, a pane snapshot or the journal could not be read, the report is still printed with `complete: false` (text: `INCOMPLETE` and `!` lines), then the command exits 1.

```sh
$ kovan -L kovan -t studio inbox
KOVAN  INBOX   ·   studio   ·   1 item
PENDING   studio  h1797375551939000001  %0 → %2  ·  verify  ·  0h 0m  ·  Write the CLI reference
0 working   ·   0 STANDBY   ·   3 unknown   ·   * active pane
```

### `fleet`

```text
kovan fleet HOST=FILE [HOST=FILE...] [--html]
```

Combines 1–64 saved `inbox --json` files offline. `HOST` follows the session-name rule and must be unique. `FILE` must be a regular file (not a link) of at most 4 MiB. `--html` (last) prints a self-contained page with a restrictive Content-Security-Policy. Age is computed from the snapshot's `captured_ms` and the local clock. Exit 1 when any snapshot has `complete: false`, after printing. <!-- src/mux/fleet.rs:35-147 -->

```sh
kovan -L kovan inbox --all --json > studio.json
kovan fleet studio=studio.json
```

Each host shows the snapshot scope (`all` or `session`). Pending handoffs
show `age_ms` and `needs_review` as recorded at capture time. Missing metadata
in older snapshots appears as `unknown`.

## Handoff journal

These commands record task metadata in a private local journal. They never type into a pane. Accepting writes only the `@kovan-task` pane option. `--json`, when used, must be the **last** argument. Mutations print the one changed record. `history` prints an array. The text form prints `ID STATE STAGE SESSION FROM → TO TASK`, then the note on an indented second line. The state machine is described in [architecture.md](architecture.md#handoff-states). <!-- src/mux/journal.rs:250-282, 366-532 -->

### `handoff`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] handoff %FROM %TO --note TEXT [--stage STAGE] [--json]
```

Creates a `pending` record that proposes the source pane's current task title for the destination pane.

- `%FROM` and `%TO`: distinct live panes of the session, not in copy mode.
- The source must have a task title (1–120 printable characters, not ending in `;`). The destination must have no task and no other open handoff.
- `--note`: 1–1000 printable characters (no control or bidirectional-override characters).
- `--stage`: `discover`, `build` (default), `verify` or `decide`.

Example: `kovan -t studio handoff %0 %2 --note "Check flags" --stage verify --json`

### `accept`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] accept ID [--json]
```

Writes the recorded title to the destination pane and closes the record as `accepted`, or `restored` for a record created by `restore`. Refused when the record is closed, when the destination pane, window, server or process changed, or when the pane already has a different title. The intent (`assigning`) is saved before the pane is written, so an interrupted accept can be repeated safely. <!-- src/mux/journal.rs:495-525 -->

Example: `kovan -t studio accept h1797375551939000001`

### `cancel`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] cancel ID [--json]
```

Marks an open (`pending` or `assigning`) record `cancelled`. No pane is changed. With `-L`, `-S` or `-t` the record must belong to that server and session (`wrong server or session`). Without them it works for any record, also after its server has exited. <!-- src/mux/journal.rs:473-484 -->

Example: `kovan cancel h1797375551939000001`

### `restore`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] restore ID %TO [--json]
```

Writes the title of a finished handoff into another pane, also after the tmux server was started anew. The title, note, stage and sender go into a new record that ends as `restored` and names the old one as its `parent`; the old record stays as it is. Refused when the old record is not `accepted` or `restored`, and when `%TO` is not a live pane of the session, has a task, or has another open handoff on its way. Only the title is written: the conversation of the earlier pane does not come along.

Example: `kovan -t studio restore h1797375551939000001 %3 --json`

If a restore is interrupted, run `kovan history --json`. Find the child whose
`parent` matches the original ID and check its destination. If it is still
`assigning`, run `kovan -t studio accept CHILD_ID` to finish that same write.
Use `cancel CHILD_ID` to abandon the request. Cancellation leaves any title
already written in place. A second restore cannot replace an open request.

### `history`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] history [ID] [--json]
```

Reads the journal without a tmux server. With `-t`, only records whose stored session name equals `SESSION`. With `ID`, only that record (`handoff not found` and exit 1 if absent). JSON is always an array. <!-- src/mux/journal.rs:370-390 -->

Example: `kovan history --json`

## Machines

### `machines`

```text
kovan machines FILE [--json]
kovan machines FILE --config --json
kovan machines --help
```

Queries every configured endpoint concurrently (each request has a 7-second deadline) and prints the panes of all sessions on each. Exit 1 if any machine is unavailable, after printing. The text form prints `NAME · online|unavailable` followed by `NAME/PIN SESSION LABEL STATE` lines. The first column is the target used by `transfer`. <!-- src/mux/machines.rs:337-386, 585-630 -->

`--config --json` reads and checks the file in the same way, prints its entries and contacts nobody. A client that connects by itself needs no second parser for the file. [Fields](json-api.md#machines-file---config---json)

`FILE` is TOML, a regular file under 64 KiB, with 1–16 `[[machine]]` tables:

| Key | Rule |
| --- | --- |
| `name` | Required, session-name rule, unique ignoring case. |
| `ssh` | Optional SSH destination: `host` or `user@host`, ASCII letters, digits, `.`, `_`, `-`, starting alphanumeric. |
| `program` | Optional, only with `ssh`. Absolute path ending in `/kovan`, characters `A-Z a-z 0-9 / . _ -`, no `.` or `..` component. |
| `socket` | Optional local socket path. Absolute, no `;`, no control characters. Not combinable with `ssh` or `server`. |
| `server` | Optional tmux server name, default `kovan`. |
| `input` | Optional boolean. Defaults to `false`. Set to `true` for interactive attachment to this endpoint. |
| `start` | Optional boolean, only with `input` and not with `operator`. Whether a window may begin [a shell there](machines.md#a-shell-on-the-other-computer). Defaults to `false`. An older KOVAN refuses a file that has it. |
| `keep` | Optional boolean, only with `ssh`. Whether the desk may keep [one connection](machines.md#one-connection-that-the-desk-keeps). Without it: yes, but not for a key that can want a touch. |

Unknown keys are rejected. Each route (ssh, socket, server) must be unique. SSH runs with `BatchMode=yes`, `ConnectTimeout=4` and keepalives. `KOVAN_SSH_CONFIG`, if set, must be an absolute path to a file and is passed as `ssh -F`. <!-- src/mux/machines.rs:22-91, 253-295 -->

Example: `kovan machines machines.toml --json`

### `roster`

```text
kovan [-L NAME | -S SOCKET] roster [--local] [--json]
```

Runs `mesh-list --json` from `PATH` (7-second deadline) and prints each seat as `codename · role · backend · offline|ready|present`, or the cleaned rows as a JSON array. A roster row can never be selected or attached. <!-- src/mux/machines/roster.rs:13-52, 104-120 -->

`--local` (the two flags in either order) also scans every session of the local tmux server (`-L`/`-S`, else the default server) and adds one row per window named `T` + number + `-` + codename, for example `T3-reviewer`, when the codename passes the session-name rule, is not already in the roster, and the pane is available and runs a recognized agent (not `shell`). Those rows print as `CODENAME · local only · unregistered`. In JSON they carry `registered: false`, `agent_ready: false`, `alive: false`, `role: "local-only"`, `terminal_backend: "tmux"`, `pane_present: true` and `session`, while roster rows gain `registered: true`. `--local` still needs `mesh-list`. A local row grants nothing: it cannot be selected and is never ready. <!-- src/mux/machines/roster.rs:53-103 -->

Example: `kovan roster --local --json`

### `transfer`

```text
kovan transfer FILE FROM TO --id REQUEST --note TEXT [--stage STAGE]
```

Proposes the source pane's task title for an empty pane on another machine. `FROM` and `TO` are the full `MACHINE/PIN` targets printed by `machines`, on two different machines. `REQUEST` follows the session-name rule and makes the call idempotent: repeating the same origin and request ID with identical content returns the stored receipt. Different content fails. The proposal travels as JSON on the destination's stdin. The destination stores a `pending` handoff that must be accepted there. <!-- src/mux/machines.rs:462-583 -->

Prints one receipt `{"request","id","to","state"}`. Exit 1 when the destination refused (`destination refused the proposal; ...`) or no receipt arrived (`no confirmed receipt; check destination history before retrying with the same ID`).

Example: `kovan transfer machines.toml east/123.1700000000.0.0.0.456 west/789.1700000001.0.0.2.999 --id review-01 --note "Compare totals" --stage verify`

## Flow

`kovan flow --help` prints:

```text
kovan [-S SOCKET | -L SERVER] flow [--via FILE HOST] PROJECT ACTION
  enroll NAME SKILL %PANE        Register one current pane for one skill
  pause NAME | resume NAME       Control new assignments
  submit ID ORIGIN SKILL TITLE [--priority P0|P1|P2|P3]
                                 Request a level. Only the computer owner assigns it.
  status | tick | show ID        Inspect, refresh scheduling, or open a thread
  status --page N                Read page N (from 1) of a large report
  mail NAME | read ID NAME SEQ   List unread events or acknowledge through SEQ
  quiet NAME FROM TO             Mute alerts between UTC hours (0 0 clears)
  seen|accept|decline|started|heartbeat|cancel|stopped ID ACTOR ATTEMPT
  verify ID ACTOR ATTEMPT [--subject WORD]  For the version that the result names
  ask|answer ID ACTOR ATTEMPT TEXT
  result ID WORKER ATTEMPT ok|failed|partial SUMMARY EVIDENCE [--subject WORD]
  retry ID ORIGIN ATTEMPT NEW_ID  Reassign closed unsuccessful work once
  watch NAME SECONDS             Refresh queue and show new alerts
  serve NAME SECONDS             Opt in to fixed inventory checks only
  jump NAME                      Focus an enrolled local pane
  desk                           Compact read-only project view
No automatic wake in this build, even when enabled. See docs/flow.md.
```

`kovan flow` with no arguments also prints this help and exits 0. Every action runs under an exclusive lock on the state directory and, unless it only reads, saves the ledger atomically. The walkthrough is in [flow.md](flow.md). <!-- src/mux/machines/flow.rs:19-34, 467-643, 788-869 -->

| Action | Rules | Output |
| --- | --- | --- |
| `enroll NAME SKILL %PANE` | `NAME` ≠ `system`. The pane must be live and not a sidebar. A pane that appears twice through linked windows is refused. Re-enrolling replaces the binding unless the worker holds an open task. | Worker |
| `pause NAME`, `resume NAME` | `resume` rechecks the bound pane. | Worker |
| `submit ID ORIGIN SKILL TITLE [--priority LEVEL]` | `LEVEL` (P0–P3) requests priority. `ORIGIN` ≠ `system`. `TITLE` 1–120 printable characters. Replaying an identical submission returns the stored job. A different one fails with `request ID conflict`. | Job |
| `status [--page N]` | Read only. Use the returned `next_page` for the next part of a [large report](flow.md). | Report |
| `tick` | Marks overdue jobs, then dispatches waiting jobs. | Report |
| `show ID` | Read only. | Job |
| `mail NAME` | Read only. | Mail |
| `read ID NAME SEQ` | Moves `NAME`'s read cursor on job `ID` forward to `SEQ`. `SEQ` must be an event addressed to `NAME`. | Job |
| `quiet NAME FROM TO` | UTC hours 0–23. `FROM > TO` wraps midnight. `0 0` means never muted. | `[FROM,TO]` |
| `seen`, `accept`, `decline`, `started`, `heartbeat`, `cancel`, `stopped`, `verify` `ID ACTOR ATTEMPT` (`verify` also `--subject WORD`) | `ATTEMPT` must equal the job's attempt. `accept` and `started` also recheck that the worker's pane is still idle and bound. `verify` needs the same `WORD` as the result, and none if the result has none. | Job |
| `ask`/`answer ID ACTOR ATTEMPT TEXT` | `TEXT` 1–1000 printable characters. | Job |
| `result ID WORKER ATTEMPT STATUS SUMMARY EVIDENCE [--subject WORD]` | `STATUS` is `ok`, `failed` or `partial`. `SUMMARY` up to 1000 characters, `EVIDENCE` up to 512, `WORD` up to 128. Needs a recorded start. An identical repeat is accepted and anything different is refused. | Job |
| `retry ID ORIGIN ATTEMPT NEW_ID` | Only the origin, only for a `cancelled`, `declined` or `verified`-but-not-`ok` attempt. One retry per job. | Job |
| `jump NAME` | Focuses the worker's pane. Local only. | `{"pane":"%N"}` |
| `desk` | Interactive viewer on a terminal (refresh every 2 s, **Tab** switches columns, **Enter** opens a thread, **Esc** returns, **r** refreshes, **q** quits). A plain-text table when not a terminal or with `--via`. | text |
| `watch NAME SECONDS`, `serve NAME SECONDS` | Run for 1–3600 seconds: once per second `tick`, then print each new mail item for `NAME` as one JSON line, outside quiet hours. `serve` also performs the built-in inventory job for an enabled worker with skill `inventory`. Local only. | JSON lines |

The job state machine and who may perform each action are listed in [architecture.md](architecture.md#flow-ledger).

`--via FILE HOST` sends the action to machine `HOST` of a machines file over the same channel as `machines`, as a JSON array on stdin. The reply must echo the request and, for job actions, the same project and job ID. Otherwise the command fails with `delivery unconfirmed; inspect the same task ID before retrying`. A refusal by the remote coordinator gives `coordinator refused request`, with `conflict`, `busy`, `unavailable` or `repeated` behind it where the coordinator names the reason. An older one names fewer. `watch`, `serve` and `jump` are refused remotely. <!-- src/mux/machines/flow.rs:772-858 -->

Example: `kovan -L kovan flow studio submit docs1 author review "Check the install guide"`

## Optional tools

### `review`

```text
kovan review [--staged] [--json]
kovan review --pr NUMBER [--repo OWNER/REPO] [--json]
kovan review --prs [--repo OWNER/REPO] [--json]
kovan review --open [BRANCH] [--base BRANCH] [--repo OWNER/REPO] [--title TEXT] [--body-file FILE] [--draft]
kovan review --pr NUMBER --comments [--after PLACE] [--wait [--timeout-ms N]] [--everybody] [--repo OWNER/REPO] [--json]
kovan review --help
```

`kovan review --help` prints:

```text
kovan review                     Unstaged changes, and the names of new files
kovan review --staged            Staged changes
kovan review --pr NUMBER [--repo OWNER/REPO]   GitHub pull request
kovan review --prs [--repo OWNER/REPO]         Up to 50 open pull requests
kovan review --pr NUMBER --comments [--wait]   What was written about it, for the agent that opened it
kovan review --open [BRANCH]     Read a branch that is on GitHub, then open a pull request
Add --json to any review command for one JSON document without the viewer.
Local reviews cover the entire repository. ␉ marks a tab and ␍ marks a carriage return.
GitHub views use the configured gh CLI. Pipe output for plain text.
```

The viewer only reads. **New files** that Git does not know yet stand above the changes, by name and never by what is in them: 200 at most, and how many more there are. Files that `.gitignore` leaves out are left out here, too. The GitHub forms call the `gh` CLI. With `--json`, the command prints [one JSON document](json-api.md#review---json) even on a terminal. Otherwise piped output is plain text headed `KOVAN · ...`. <!-- src/review.rs:22-74, 459-474 -->

Example: `kovan review --staged | less`

#### Open a pull request

`kovan review --open` shows what a pull request would show, and opens it after you have typed `yes`. It works at a terminal only, and there is no option that answers for you.

1. **KOVAN pushes nothing.** The branch has to be on GitHub. Without `BRANCH` it is the one of this folder, and if GitHub has another commit of it than you, the command says so and ends.
2. **You read GitHub's own difference** between the base (`--base`, or the default branch) and the branch. Leave the viewer with **q**. Ctrl-C stops.
3. **Then everything that goes out stands on the screen:** the repository and who can read it, base and branch, the full commit, the commits, the files, title and text. It also says how far you have looked, and which files are in it whose lines GitHub does not show.
4. **Type `yes`.** Anything else opens nothing, and what was typed before the question does not count. If the branch moves while you read, nothing is opened.

A single commit gives title and text. With several, give `--title`. A title or text with signs that cannot be seen is refused. Both branches must be in one repository; for a fork use `gh pr create`. This is a way with open eyes and not a lock: an agent that has `gh` can open a request without it.

#### Comments for the agent that opened it

`kovan review --pr NUMBER --comments` prints reviews, remarks at a line and what stands below the request, oldest first. Its last line has the place to go on from: with `--after PLACE` each comes once. Edits, and whether a thread is resolved, are not reported.

An agent runs it itself in the background with `--wait`. It ends when something new is there, or when the request is merged or closed, and its own CLI tells it so. KOVAN looks every 45 seconds and types nothing into its pane.

| Exit | Meaning |
| ---: | --- |
| 0 | Printed. With `--wait`: something new, or the request is merged or closed. |
| 124 | Nothing new until the time was over (`--timeout-ms`, one hour without it). |
| 1 | No such request, or no answer from GitHub three times in a row. |

- Only people who may write to the repository are shown and end the waiting. `--everybody` shows all; without it the others are counted.
- Each line from outside begins with `| `. It is information from GitHub and not a word of the person at this computer.
- The agent's own answers come back as well. Take the new place after it has answered.

Example: `kovan review --pr 17 --comments --wait --after 20261223100000.3-20261223110000.9`

### `browse`

```text
kovan browse [URL]
```

Linux only. Runs the bundled GTK/WebKit companion with `python3 -I -B`. Its navigation policy accepts HTTPS and loopback HTTP. Fails with a dependency hint when Python 3, GTK 3 or WebKit2GTK 4.1 is missing. <!-- src/extras.rs:40-56, src/browser.py -->

Example: `kovan browse https://example.org`

### `remote`

```text
kovan remote [--print] HOST [NAME]
```

Runs `ssh -t -- HOST kovan start NAME` (default `main`). `HOST` must be an alias or `user@host` of ASCII letters, digits, `.`, `_`, `-`. `--print` only prints the command. <!-- src/extras.rs:4-38 -->

Example: `kovan remote --print build-box studio`

### `modules`

```text
kovan modules add PATH
kovan modules on NAME
kovan modules off NAME
kovan modules forget NAME
kovan modules --json
kovan modules count NAME [--as LABEL] --json
kovan modules questions NAME --json
kovan modules turns NAME --json
kovan modules recent NAME --json
```

On Linux, register an installed archive with its absolute path. A new entry starts off.
`on` asks before allowing future checks to run the program with your rights.
`off` stops future checks without asking, even when the archive is gone.
`forget` drops a disabled entry only. Files and records stay in place.
See [registration and upgrades](modules.md#manage-the-list) for prompts and exit codes.

A module is a program by itself that you have added to KOVAN and can take off again. This command lists yours and asks each one that is switched on who it is. With `count` it asks one of them how many messages wait, and with `questions` for three numbers about questions put to several names. With `turns` it asks which next step open tasks wait for, and with `recent` how many decisions there are and what the last 24 hours have brought. KOVAN receives the numbers alone: no message, no title, no sender and no length. It changes nothing. Linux only for now.

Your list is `~/.config/kovan/modules-v1.json`. KOVAN looks in no other place and starts nothing else:

```json
{"version": 1, "modules": {"mesh-NAME": {"path": "/home/you/NAME/active/mesh-NAME.pyz", "sha256": "64 hex digits", "enabled": true}}}
```

- The list and the program have to be files that you alone can read and write, each with one name. On the way to them nobody else may be able to write into a folder, and no step may be a link.
- The program is started only when its SHA-256 is the one in the list. The sum says which program it is, not who made it.
- It runs with your rights, like every program that you start. It gets no variable of your shell but its home, and it has two seconds to answer.

Exit 0 with a JSON array, `[]` when you have added none. When the list itself cannot be read or trusted, the command says why and exits 1; it never calls that "none". For a module that is not started, standard error names the folder or the file. [Fields](json-api.md#modules---json)

**`count`** works with a module whose row has `unread` in `counts`. The module counts in its own records.

- With `--as LABEL` the number is for one name, for example `--as codex`; without it, for all names together. A label begins with a letter or a digit; then letters, digits, `-` and `_` follow, 48 at most, none with an accent.
- A label is a name that anybody can write. A name that nobody uses gives 0 like one whose messages are all read. Any program of your account can ask for the number, and other accounts on this computer can see the label for that moment, so take no person's full name.
- `"unread": null` means that the number is **not known**, and `why` says why. That is another thing than 0.

**`questions`** works with a module whose row has `questions` in `counts`. Such a module keeps questions that somebody has put to several names at once. The answer has three numbers, for all names together: `waiting` (the wait is still open), `unhandled` (the wait has ended and the one who asked has not marked the result) and `newer` (single answers that came after the end and are not marked yet). Do not add them up: one question can stand under `unhandled` while its late answers stand under `newer`. `null` means **not known**, and `why` says why. Exit codes are those of `count`. There is no `--as` here; with it the command exits 2. [Fields](json-api.md#modules-questions)

This has nothing to do with [`kovan question`](#question), which shows what an agent asks on its screen.

**`turns`** and **`recent`** work in the same way, each with a module whose row has that word in `counts`. `turns` gives six numbers, the open tasks by the step that they wait for; each task counts once. `recent` gives three: `decisions` (all of them), `posts_24h` (the decisions of the last 24 hours, which are already in the first number) and `replies_24h` (the replies of the last 24 hours). `null` means **not known**, and `why` says why. Exit codes are those of `count`; there is no `--as`. Fields: [turns](json-api.md#modules-turns), [recent](json-api.md#modules-recent).

Exit 0 with one JSON object, also when the number is not known; 1 when the module does not stand in your list or the list cannot be trusted; 2 when the module's name or the label cannot be one. [Fields](json-api.md#modules-count)

## Doctor and check-up

```text
kovan doctor [--json] [--smoke]
kovan check-up [--json] [--smoke]
```

Both names run the same offline check. The default report checks the bundled tmux version, shell lookup, interactive terminal and availability of optional tools. The human report shows the executable paths. The JSON form omits them. Add `--smoke` to start, inspect and close one isolated tmux session. It never attaches to a user session. When the environment holds a name that sounds like the session of an agent and that KOVAN does not know, a notice `session` says the name and never the value. [Why](../SECURITY.md#the-session-of-an-agent) The line `connection` says whether the machine desk can keep [one SSH connection to each computer](machines.md#one-connection-that-the-desk-keeps), and what is missing.

JSON schema 1 has `version`, `os`, `arch`, `ready` and a `checks` array. Each item has `id`, `status`, `message` and `fix`. Only a `fail` status makes `ready` false and returns exit code 1. Informational and optional notices allow exit code 0. A detected program on PATH may still require authentication. [Distribution guide](distribution.md)

## Update

Without a word behind it the command asks before it changes anything. **With `--back` it changes at once, without a question,** and needs no network.

```text
kovan update [--back]
kovan update --check [--json]
```

`kovan update` brings the newest signed release into the installation whose program you call, and into no other one. Because it asks, it needs a terminal. The signature is checked with the key that is built into the running KOVAN, and an older or equal version is not taken. `kovan update --back` goes back to the version before. Repeating it changes nothing. `kovan update` prints the command for the way back; copy it exactly as printed. If `kovan` would start a different copy or is not found, it includes the full path. Use the same path to go forward again.

It works for an installation in a folder that belongs to you. For the Ubuntu package, Homebrew and npm it changes nothing and says how to update there. The exit status is 0 also when you answer no or when no newer version is offered, and 1 when it stops. With `KOVAN_ARCHIVE_DIR`, an absolute path, it takes the files of a release from that folder: `install.sh`, `SHA256SUMS`, `SHA256SUMS.sig` and the archive for this system. It checks the signature all the same. [Step by step](install.md#with-kovan-update)

`kovan update --check` only looks: is a newer release offered that is signed and has a package for this computer? It changes nothing, asks nothing and needs no terminal. It also says how this copy gets a newer one. "No newer version" means that the page offers none. It cannot tell you that there is none. When it cannot find out, it says why; that is no "up to date". A look takes 20 seconds at most. The exit status is 0 with each of these answers and 2 when the command was written wrongly. `--json` is for programs: [the fields](json-api.md#update---check)

It asks GitHub for three small files, and only when you ask. GitHub sees this computer's address and the time, as with any download. KOVAN adds no name, no version of its own and no count.

## Language

```text
kovan language [en|tr|system]
kovan language --json
kovan language --if-unset en|tr|system
```

KOVAN opens in English. `kovan language tr` keeps Turkish for you, `en` English. With `system` the first of `LC_ALL`, `LC_MESSAGES` and `LANG` that is set decides: Turkish when it names Turkish, otherwise English. The answer counts for what you open from then on. What runs keeps its language, and no agent is touched.

Without a word it says which language is on and what decided it: `KOVAN_LANGUAGE`, your choice, or nothing. `KOVAN_LANGUAGE=en` or `tr` goes before your choice for whatever runs with it.

Your choice is one word in `~/.config/kovan/language`. If it cannot be read and there is no explicit override, KOVAN uses English and `kovan language` explains why. A running session keeps its language until `kovan start NAME`. Each computer has its own choice.

The command needs no terminal. `--json` reports the effective `language`, its `decided_by` field (`variable`, `choice` or `default`), the saved `choice` or null, and `fault` (a code or null). These fields are independent of the display language. For a one-time migration, `--if-unset` saves a preference only when none exists, without replacing a choice made on another screen.

## Settings

```text
kovan settings [--json|--screen]
kovan settings worktrees|links|clipboard use|forbidden
```

Three switches, `worktrees`, `links` and `clipboard`. **All start at `forbidden`.** The first lets `kovan launch --worktree` give an agent a [git worktree of its own](worktrees.md). The second lets `--link` put [links to heavy folders](worktrees.md#heavy-folders-as-links) into it.

The third, `clipboard`, lets what is copied in a pane reach the clipboard of the terminal that shows it. It counts for servers that KOVAN begins after the change; one that runs stays as it is, in both directions, until it ends. The command says so in the first line behind its last empty line when a server runs, and behind `forbidden` it names the line that stops the copies of a running one at once. On such a server KOVAN sets tmux's `set-clipboard on`, and that has effects beyond KOVAN's own [views](#independent-keyboard-view):

- A terminal in which you have opened KOVAN or attached tmux gets the copies of the panes that it shows, not those of other windows. Whether it takes them is a setting of that terminal, and nothing tells you.
- While the setting is on, tmux's paste key gives the newest copy, also one that a program has made.
- A program that asks its terminal what the clipboard holds gets no answer: `get-clipboard off` goes first. Where tmux does not have that option, as version 3.4, the switch does nothing. Who can run `tmux` commands on that server can read its buffers, as before.
- Some programs copy in a way of their own, which this switch does not change. Codex sends its copy in a form that tmux does not hand on. On the computer in front of you it uses the clipboard directly; without a display, for example over ssh, its copy arrives nowhere, although Codex says that it was sent. On a Mac, Claude Code writes to the clipboard directly, with or without this setting. Seen with Codex 0.180 and Claude Code 2.1.356 in December 2026.

**A tmux server of your own** is not included, and KOVAN does not change it. When another server runs, `kovan settings clipboard use` says two lines that you can type into a shell there. The two lines have the same effects there as on KOVAN's own server: every terminal attached to it gets what is copied in the panes it shows, without a notice, and tmux's paste key gives the newest copy, also one that a program has made. For good they go into `~/.tmux.conf`, in this form:

```text
set-option -sq get-clipboard off
if-shell -F '#{==:#{get-clipboard},off}' {
    set-option -s set-clipboard on
    set-option -s @kovan-copies 0
    set-hook -g pane-set-clipboard[5682] "set-option -pF @kovan-copied '#{e|+:0#{@kovan-copied},1}' ; set-option -pF @kovan-copied-as '#{buffer_name}' ; set-option -sF @kovan-copies '#{e|+:0#{@kovan-copies},1}'"
}
```

To undo it, type this line there. It sets the values that tmux begins with; if you had others, put yours in their place:

```text
tmux set-hook -gu 'pane-set-clipboard[5682]' && tmux set-option -su @kovan-copies && tmux set-option -s set-clipboard external && tmux set-option -s get-clipboard buffer
```

Without an argument the command shows for each switch what counts and who decides it. It writes nothing. The second form changes one switch for you. It needs a terminal and refuses when an agent has started it. It changes one word in the file. Notes, order and keys that it does not know stay.

**Your file** is `.config/kovan/settings.toml` in the home that the computer names for your account:

```toml
worktrees = "forbidden"
links = "forbidden"
clipboard = "forbidden"
```

`HOME` and `XDG_CONFIG_HOME` are not asked, because a project can set variables for whoever works in it. Nothing in a repository, a task or a report of an agent changes a switch.

**The owner of the computer** can lock a switch with `forbidden` in `/etc/kovan/settings.toml`, a file of root. The word `use` there allows nothing. A key that KOVAN does not know locks all, because a slip of the pen was meant as a lock. `KOVAN_WORKTREES=forbidden`, `KOVAN_LINKS=forbidden` and `KOVAN_CLIPBOARD=forbidden` do the same for one command. Any other word in them forbids too.

**When in doubt it is forbidden, with the reason:** a file that is no TOML, belongs to another account, can be written by others, is larger than 64 KiB, or is a link. The folder `kovan` may not be a link either. On a Mac an access list (`ls -le`) can let another account write although the mode does not show it; KOVAN does not look at such lists. If you keep `~/.config` itself in a git repository, that repository decides what stands in the file.

`links` has no effect while `worktrees` is forbidden.

These switches bind KOVAN. An agent runs with your rights: it can write your file itself, type this command into another pane of yours, and type `git worktree`. The lock of root holds against the first two and not against the third.

`--json` prints `version`, `path`, `owner_path`, `flow_auto_wake`, `unknown` and `switches`. Each switch has `name`, `state` (`use` or `forbidden`), `in_effect` (whether KOVAN may do it now), `held_by` (`nobody`, `person`, `owner` or `variable`), `fault` and `variable`. `fault` is null, or why a file does not count: `link`, `not_a_file`, `wrong_owner`, `others_can_write`, `too_large`, `not_toml`, `unknown_word`, `unknown_key`, `unreadable` or `no_home`.

**,** in [Home](keyboard.md#settings) shows the same switches as a screen. `--screen` opens that screen alone, for a window that has a terminal for it. **q** or **Esc** ends it with exit 0. Without a terminal it is exit 1.

Example: `kovan settings worktrees forbidden`

## Version and help

```text
kovan --version | -V      # prints "kovan 0.9.0-alpha.26", plus " (COMMIT)" when built with KOVAN_BUILD_REVISION
                          # and " (COMMIT, build ID)" when KOVAN_BUILD_ID is also set, or " (build ID)" without
                          # a revision; ID = 1-64 of A-Z a-z 0-9 . _ + -, anything else is left out
kovan --help | -h | help  # prints the overview to stdout, exit 0
```

## Internal verbs

KOVAN starts these verbs for itself. They check that they run in the expected context and are not a stable interface.

| Verb | Started by | Role |
| --- | --- | --- |
| `sidebar $SESSION:@WINDOW` | `open` | Runs the sidebar. Refuses unless its own PID is the pane's PID. <!-- src/mux.rs:931-983 --> |
| `sample N` | `demo` | One offline example pane (N = 0, 1, 2). |
| `internal-rail SOCKET FILE` | `desk` | The rail inside the private desk server. |
| `internal-machines FILE local\|mesh` | `desk --machines` | The machine rail. |
| `machine-welcome` | `desk --machines` | Placeholder right pane. |
| `machine-inventory` | `machines`, machine desk | Prints the inventory JSON of the selected server. |
| `operator-site-list --json [--expect INSTANCE]` | site list protocol | Invoke the approved site CLI by absolute path on the socket host with `-S PATH`. Every read requires a matching grant beside that CLI at `PREFIX/lib/kovan/machine-operator.toml`. Exit 0 returns `kovan.site-list.v1`, an opaque instance string and only permitted panels. An empty list is a successful observation. Exit 1 means unavailable, 3 means a different server, 4 means the same server recreated its socket, and 5 means the grant is missing, unreadable, insufficiently private, empty of session names or for another socket. For exit 5, only standard error names the reason and the installed grant file. It omits the configured socket and session names. Invalid TOML fails closed with exit 1. A valid grant with no currently matching sessions returns 0 and an empty list. Discard output on any failure. Never drop the expected instance until the user explicitly selects the site again. This command neither attaches a client nor grants input. |
| `machine-join PIN --interactive` | machine desk | Requires an explicit input request. Rechecks the pin, refuses managed sockets and attaches with `-E -f ignore-size`. Refuses a session whose `detach-on-destroy` is not `on`: tmux would move the terminal to another session at its end, and the next key with it. KOVAN looks at this when the join starts. When somebody changes the option afterwards, the old danger is there again; an own view does not depend on it. |
| `machine-join PIN --interactive --own-window` | terminal | Open a private view of one pinned pane. Use `--operator` instead of `--interactive` when the original session has an operator keyboard grant. |
| `machine-join PIN --interactive --own-window --follow-pane` | terminal | The same for a shell: the view stays with the pane while programs come and go in it. |
| `machine-join PIN --interactive --own-window --fit` | terminal | The same, and the pane gets the size of this terminal while nobody else looks at it. |
| `machine-join PIN --interactive --own-window --beside` | terminal | The same for a pane that shares its tmux window with others. |
| `machine-receive PIN` | `transfer` | Reads a proposal from stdin and prints a receipt, or `refused` with exit 0. |
| `machine-begin PIN ID` | a window on another computer | Begins one shell in the folder of that pane, on the same server, and prints one line: `{"format":1,"id":ID,"pin":PIN,"session":NAME,"folder":PATH,"home_instead":false,"new":true}`. `PIN` in the answer is the new pane. `ID` has 32 signs of `0-9a-f`, new for each wish; the same one never begins a second shell and gives the first one back, with `"new":false`. When no program can begin in that folder any more, it is the home folder and `home_instead` is `true`. It begins no server, takes nothing of the surroundings of the call into the shell, and refuses a managed server and a pin that no longer fits. An answer that got lost says nothing: ask `machine-begun`. |
| `machine-begun ID` | a window on another computer | Begins nothing. Prints the same line for the shell of this ID as long as it runs, or `"pin":null`. An ID that stands on more than one pane, or where no shell runs, is an error. |
| `machine-flow` | `flow --via` | Reads a JSON argument array from stdin and prints the flow reply. |

### Independent keyboard view

Use `kovan -S SOCKET machine-join PIN --interactive --own-window` with the six numeric pin fields from the inventory. Press Ctrl-] to leave. In the middle of a paste this sends its end marker first. Without `--own-window`, the normal shared attachment is unchanged.

The independent view shows the pane with its colours, attributes, line drawing and cursor, also its shape, clipped to the terminal width. In a smaller terminal it shows the end of the pane, and always the cursor: a narrow one moves to the side with it. Links, titles and clipboard requests in the captured text do not pass; `--links` and `--copies`, described below, are for the first and the last. The view looks at the source again a few milliseconds after a key and more seldom while nothing changes: at least every 0.4 seconds. While only the program writes it shows at most twelve pictures in a second, and with `--smooth` some thirty: that is twice as much for the line, so use SSH compression (`Compression=yes`) and ask for faster output over a network only with frame receipts, described below. A key or a new size of your terminal wakes it at once. While a program says that it is in the middle of a picture (`ESC [ ? 2026 h`), the last whole one stays, for 400 ms at the most from the moment that the view sees it. While the tmux server does not answer, as on a computer under load, the last picture stays for up to 30 seconds. A key that nobody answers ends the view, for nobody knows then whether it has arrived. It forwards keyboard bytes directly to the pinned pane. Your terminal is asked for the same cursor key and mouse modes as the program asked for. The mouse modes stay off while rows above or columns at the left are cut off. It creates no source session or attached client, changes no selection or size, and offers no tmux prefix commands. Another client can change windows without redirecting this keyboard.

Shift+Page Up opens the history of this pane in your view. Shift+Home jumps to the start and Shift+End returns to the present. Ctrl+Shift with the up or down arrow moves one line. In history you can also use Page Up, Page Down, the arrows, Home and End without Shift. The last row shows how far back you are.

**Press Shift+End and check the current prompt before typing or pasting.** When an ordinary key returns you from history and that same input batch contains Enter, KOVAN discards the batch. Type your answer again once you see the prompt. Ctrl-C and marked pastes still go through.

If a program clears its history or switches to the alternate screen while you are looking back, the last row stays until you return. Lines keep their place as new output arrives, although wrapping can change when the width changes. Programs using the alternate screen, such as editors, handle their own keys. Some terminals reserve Shift+Page Up. GNOME Terminal passes it on to this view.

Without paste markers, fast typing can look like a paste. For short text in a single read, KOVAN recognizes a paste when the first two nonempty lines each have at least two visible, non-space characters. For example, `one` + Enter + `two` reaches the pane intact. `yes` + Enter + `x` returns you to the present without sending that batch. A separate read can still reach the program.

On the other screen, which this view uses, many terminals make arrow keys of the mouse wheel, and an agent would take them for a choice. The view switches that off (mode `?1007`), so the wheel does nothing there. A window around the view can give it the wheel as reports of the mouse, `ESC [ < 64 ; column ; row M` for one step up and 65 for down, while the program has not asked for the mouse. KOVAN Desktop does. Each report moves by three lines. While a program has the other screen it does nothing, and it is never typed.

The view follows the pane's bracketed paste mode. When both the application and your terminal support it, pasted lines arrive inside one pair of paste markers. Otherwise each newline can act as Enter. When a program changes its paste mode between two looks, as a prompt does at each line and `vi` at each colon, what somebody types is sent under the new mode. A paste is never sent under another mode than the one it was made in: that stops the view. A paste with markers right behind a command is the one that waits: a shell wants markers at its prompt alone, so the first part of it waits up to 300 ms for the next prompt, and arrives there whole. To know the mode, the view puts a status question (`ESC [5n`) behind each such change and takes what your terminal sends before its answer as made under the old mode. Until then an Escape key waits, because a cut paste marker begins with the same byte. A terminal that has not answered after two seconds counts as one that never does. Text without markers counts as a paste when more text stands behind a line end in it, when more than 32 letters come in one read, or when a line end comes at once behind a part of such a paste. So a single short line that is copied with its end looks like typing.

When such text was sent before your terminal knew that the program wants markers, for example two lines typed ahead while a command ran and the connection stood still, the view puts the markers around it itself. The program gets it as a paste: it stands at the prompt, nothing of it runs by itself, and your next Enter runs it. That needs a shell that asks for paste markers at its prompt, as zsh and a newer bash do. The old bash of macOS (3.2) knows none and runs such lines at once. So a line that you typed ahead for a program to read, a password for example, can stand there for all to see when that program has ended meanwhile: look before you press Enter. Control keys in it, such as Ctrl-C, go as keys. Text with an Escape in it is refused, and that stops the view.

The view binds to the same process identity as `snapshot` (PID and start time). It stops when that identity changes or becomes unavailable, including when a foreground job hands the terminal back to its shell. It works on Linux and macOS. Where `snapshot` cannot identify a process, `--own-window` refuses input.

With `--follow-pane` the view is bound to the pane and its first process alone, as a terminal is. Use it for a shell: programs come and go in the pane, and the view ends with the shell. **Do not use it for an agent.** When the agent ends, what you type for it reaches the shell behind it, and the shell runs it. `snapshot --views` lists such a view with the pane that it shows, and says nothing about the program that gets its keys: a window compares the `process` of the pane between two readings. While a program has the other screen, as `less` and `vim` do, the terminal makes arrow keys of the wheel, and the program scrolls.

With `--sight` the terminal around the view says whether somebody sees it: `ESC [ 2 t` when nobody does any more, for example because another tab is in front, and `ESC [ 1 t` when somebody does again. These are the words of terminals for a window that is closed to an icon, and for an open one. They never reach the pane when each of them comes in one write, and in a paste they are text. While nobody sees it the view looks once in five seconds, and at once when it is seen again. Send `ESC [ 1 t` before you show the terminal and before a key: a key that comes without it wakes the view, too, but when something has changed meanwhile it only shows that and does nothing else, because it could answer something that was not on the screen. Use this flag only in a program that sends the words; a terminal that you start by hand does not.

With `--sight --present` the view also says when the picture of now is there: `ESC ] 5682 ; present ESC \`, once for each `ESC [ 1 t` and in their order, also when nothing has changed. A program that shows a view on another computer can hold the keys until this answer has come: over a slow line somebody could otherwise press Enter for a question that is still on the screen and no longer in the pane. Other bytes are no proof, because a new size draws the old picture anew. No program in the pane can write this answer: of what it writes only letters and colours pass the view.

With `--sight --present --sizes` the view says when its pane is smaller than its terminal, for example because a phone looks at the same agent: `ESC ] 5682 ; size ; COLUMNS ; ROWS ESC \`, with the size of the pane, once it has been so for half a second and again at each other size. `ESC ] 5682 ; size ; 0 ; 0 ESC \` says that it fits again. While all is as it should be nothing is said, and nothing about a pane that shares its window with others. Who holds the size it does not say, because tmux does not tell.

With `--sight --look` the terminal around the view says its colours: `ESC ] 5682 ; look ; TEXT ; GROUND ESC \`, each as six hexadecimal digits in small letters, once at the start and again when they change. Many programs ask for them (`OSC 10`, `OSC 11`, or the light or dark mode, `CSI ? 996 n`) to choose their own. tmux knows them only from the terminal of an attached client, and a view is no client. So the view leaves them in the pane option `@kovan-look`, and the tmux that comes with KOVAN answers with them while no attached terminal knows its own. A program that has asked to hear of a change (mode 2031) is told, as long as it is the one in front. Panes that no window has shown yet get the colours that were said last on that server; a view with `--operator` changes its own pane alone. Nothing is painted in another colour for it. A tmux without this patch, also a server that an older KOVAN has begun, gives no answer, as before.

With `--own-window --sight --smooth --frame-ack`, a changed picture ends with `ESC ] 5682 ; frame ; N ESC \`, before any `present` answer. When the window has consumed the picture it sends `ESC ] 5682 ; ack ; N ESC \` in its input stream, in order with the keys and outside any paste. N starts at 1 and is a positive decimal 64-bit unsigned integer without leading zeros. Only the number of the outstanding picture counts. The view reads keys and keeps looking at the pane while it waits, then sends the newest picture. It waits at most 400 ms before falling back to ordinary output. The view keeps numbering pictures at that pace. Only a timely receipt for its latest picture restores fast output. A receipt says nothing about painting, focus or permission to type. Keep using `--present` for visibility changes. If `own_view` lacks either flag, leave both `--smooth` and `--frame-ack` off for a remote view.

With `--sight --past` the terminal around the view can draw a bar that says how far back somebody looks and that a hand can pull at. The view says `ESC ] 5682 ; past ; BELOW ; MOST ESC \` whenever that has changed: so many lines lie below the last one that is shown, and so many there can be. With a zero in front it shows the present, and with two there is nothing to look back to. `ESC ] 5682 ; past ; N ESC \`, with one to nine digits, shows what stands N lines back, 0 the present, and more than there can be the oldest line. It moves this view alone, as the wheel does, and nothing of it reaches the program in the pane. While nobody sees the view, or a program has the other screen, it moves nothing. Each of them gets one answer, behind the picture that it has led to and also when nothing has moved: the same word with the wish at its end, `ESC ] 5682 ; past ; BELOW ; MOST ; N ESC \`. Both forms say where the view is, and before the first of them it is as if it had said two zeros. Send the next wish when the one before has its answer; a view that ends answers none. Behind a wish of 0 hold the keys until the answer has come: a question can stand there that nobody has read. Behind any other one a key only leads back to the present. Never put such a word between the marks of a paste, where it is text.

With `--sight --copies` the terminal around the view gets what is copied in the pane, by its program or by a person in tmux's copy mode: `ESC ] 52 ; c ; BASE64 ESC \`, once and whole; of several copies between two looks the last. It needs [`kovan settings clipboard use`](#settings) and a server that KOVAN has begun after that; anywhere else the view says `ESC ] 5682 ; copied ; off ESC \` once, and nothing comes. A view gives only the text of its own pane. In place of a text it can say why there is none, in the same form: `unsure` when another pane has copied in the same moment or the buffer is gone, so that nobody can tell whose the text is; `unseen` for what was copied while nobody saw the view; `long` for more than 786,426 bytes, which is what fits into a word of one mebibyte. A longer word of a program tmux drops itself, and nobody hears of it. What was copied before the view began is not brought up. It is for writing only: KOVAN never asks a terminal what its clipboard holds. The program around the view decides whether a copy reaches your clipboard, and ought to show that it did.

With `--sight --escape` the terminal around the view says which Escape is a key: behind each key whose bytes end with one it sends `ESC ] 5682 ; escape ESC \`, in the same write. An arrow and a word such as `ESC [ 1 t` begin with the same byte, and a slow line can part them right behind it. Without the flag a lone Escape is a key after 25 ms, and an agent stops its turn for it. With it the view waits up to a second for the rest; a real Escape goes at once, since its word comes with it.

With `--links` the view passes on the address that a program has put behind words (`ESC ] 8 ; ; ADDRESS ESC \`), for a terminal that shows it before it opens it. Only a whole address of `http` or `https` comes through: at most 2,048 letters, a host, no name or password before it, and only the letters that an address is made of. Everything else stays words. Without the flag no address leaves the view, and a program that starts it has to show the address to the person, because the words can say something else.

With `--sight --answer` the terminal around the view can say: give this question this digit. `ESC ] 5682 ; answer ; HASH ; N ESC \`, with the `hash` that `kovan question` gives and a digit from 1 to 9. The view reads the question once more, and tmux sends the digit only when it has read nothing more from the agent since that look. A person who presses a button for a question that they have read so does not answer another one that stands there by then. How close it can come is said below the table. The view says `ESC ] 5682 ; answered ; HASH ; WORD ESC \`:

| Word | Meaning |
| --- | --- |
| `sent` | The digit went to that question. |
| `changed` | Another question stands there, or none. Nothing was sent. |
| `moving` | It is the question, but for a second something else on the screen never stood still. Nothing was sent. |
| `refused` | Nothing was sent: the digit is none of its choices, the question is not to be seen whole, the pane is in copy mode, nobody sees the view, the agent has not answered yet to the digit before for the same question, or the tmux of that pane does not count what a pane writes (`pane_output_generation`). |

Behind a digit, from this view or any other on this computer, no other one goes before the agent has written something. The same question gets a second one only when three seconds are over as well: until then the next question could be on its way. A question in a pane that has another size since then counts as the same one. The pane keeps the last digit for that, in `@kovan-answered`. Keys that somebody types in this very view count as an answer, too, until the agent has written something; a click does not, and keys from another view or terminal are not seen. Without an answer nobody can tell whether the digit was sent: look at the terminal. What an agent has decided and not written yet, or what is on its way to tmux, no program can know; with a made-up agent that asked a new question every 1 to 50 ms, 17 of 1,181 digits met one that was at most 0.75 ms old on a Linux computer, and 4 of 188 one that was at most 7.1 ms old on a busy Mac (December 2026). An agent that thinks for longer than three seconds with its old question on the screen and something turning beside it gets a second digit when somebody gives one. The word is taken by a view alone, which has the keyboard already, and never from a program in the pane. A word that begins like this one is never a key, also when it is cut off or unknown; in a paste it is text.

A program that waits for this answer needs a limit of time. A word that falls into an open paste is text, and one that the line cuts is keys, so both stay without an answer. After some seconds without one, close the view and open a new one.

An own view wants its pane alone in the tmux window, or beside KOVAN's own sidebar. With `--beside` it takes a pane from a window that somebody has split, too: two agents next to each other, each in a view of its own. It reads this one pane and types into it, whatever happens beside it: somebody may split, swap, enlarge or close the others while you type. While `synchronize-panes` ties panes together, on the window or on the pane, it shows and types nothing. Beside a neighbour the view changes no size, also with `--fit`; when the pane stands alone again, `--fit` begins anew.

A view changes no size: a pane that is smaller than your terminal leaves the rest of it empty, and of a larger one you see a part. With `--fit` the pane gets the size of your terminal, once for each size that it has, and again when you type after another view has changed it. This happens only while nobody else looks: no tmux client is attached to a session with this window, the window holds this pane alone or beside KOVAN's own sidebar, which keeps its width, and nobody has given it a size of its own (`window-size` on the window, as `resize-window` sets it), before or after the start of the view. A terminal of less than 40 columns or 10 rows changes nothing. The view leaves no option behind: the next client that attaches decides on the size, as always. When you leave, the pane keeps its last size.

Use Ctrl-] to leave or send TERM to stop the view. On exit, including TERM, HUP, INT and QUIT, the view discards unread input and restores the terminal. It asks the terminal where its cursor is, and discards everything up to the answer, up to the end of an open paste, and until nothing has come for a moment. This takes as long as the terminal sends, and a line on the screen says so. A terminal that never answers is done when nothing has come for 2 seconds.

A pause is no proof that a paste has ended, and a paste without markers has no end that the view could see. So the view leaves by itself only when it can prove that nothing is on its way:

| What came last | On the way out |
| --- | --- |
| Nothing, or only keys with a name, control keys and the mouse | leaves |
| Text, all of it while the program wants paste markers and your terminal has said that it makes them | leaves |
| A paste between its markers, and nothing behind its end | leaves |
| Any text without that proof, however little, also when the view ends by itself or by TERM | asks |
| The terminal does not answer any more | asks after 2 seconds |
| A paste whose end marker has not come | waits for the marker |
| Anything, in a view with `--last`, or one that a program has opened for itself, as KOVAN Desktop does | leaves at once: the terminal ends with it |

With `--last` whoever starts the view says that nothing reads the terminal after it. Only the starter can know that: the whole way to the keyboard has to end with the view. Do not use it by hand over SSH or for the first program of a multiplexer's pane, where a shell or a neighbour goes on reading. Without `--last` the last row holds for a view that was opened with `--view` and is the first program of its terminal, while none of `SSH_CONNECTION`, `SSH_TTY`, `TMUX`, `STY` and `ZELLIJ` says that its keys come from another terminal.

At the start the view asks your terminal for paste markers and whether it makes them now (`ESC [?2004$p`). A terminal that says no, or does not know this question, gives no proof, and there the view asks after any text. GNOME Terminal, tmux 3.8 and KOVAN Desktop answer it. No question can see past a program between the view and your terminal: a multiplexer that knows the markers answers for itself, also when the terminal around it makes none.

It asks in the last row: `Type 4821 to leave`. The digits are new each time. They count after half a second in which nothing else has come, and any other key but Enter clears them. Without them the view leaves when nothing at all has come for 30 seconds. On macOS the view may ask once more often than on Linux, because a terminal there hands over less at a time and the view cannot always tell that a paste has ended. What comes after that reaches the program behind the view, and a shell runs it line by line. A script that sends TERM behind text has to close the terminal, wait, or use KILL. Paste a large text into the program's own window, not into this view.

When nobody reads the terminal around the view any more, for example because its window hangs, TERM, HUP, INT and QUIT end it all the same: after two seconds in which nothing has moved there, what lies unread is thrown away. A terminal that is read slowly gets all of it.

SIGKILL cannot run cleanup. The view reads ahead in 256-byte chunks (up to 16 KiB queued in the process), but a forced kill can still leave the terminal in raw mode and unread text in the caller's input queue. Bytes arriving after exit also go to the caller.

The window must have exactly one live pane with input enabled; KOVAN's own sidebar beside it does not count. Set `synchronize-panes` to `off` on both the window and the pane. A pane override cannot opt a synchronized window back in. Splitting the window or enabling synchronization ends the view and discards pending input. Entering copy mode, replacing the pinned process or closing the pane also ends the view. A managed server still refuses interactive access. Operator access uses the original socket and session name. Rejoin explicitly with a fresh pin after a change.

## Pane options

KOVAN stores its per-pane state as tmux user options. Wrappers may set `@kovan-agent` (agent name used for detection) and `@kovan-name` (display label). The others are written by KOVAN: `@kovan-sidebar`, `@kovan-session`, `@kovan-ending`, `@kovan-sample`, `@kovan-report`, `@kovan-task`, `@kovan-lane`, `@kovan-unsaved` (why the layout is not saved). <!-- src/mux.rs:315-322 -->

## Activity and the read-only desk

The standard desk holds a single-instance lock per source server. Both `desk` and `desk --monitor` list panes without attaching. The activity feed can prevent an interactive attachment. Each `[[machine]]` entry defaults to monitoring. Set `input = true` only for a personal endpoint where you intend to type. Managed endpoints always refuse interactive joins.

### The activity feed

To report a background workload, publish one private JSON object at an absolute path supplied in `KOVAN_ACTIVITY_FILE`. An installed build can instead read `lib/kovan/activity.toml` under its installation prefix (the directory above the one holding the `kovan` executable), with two string fields, `socket` and `file`, both absolute paths. Its policy applies only to the matching socket. `KOVAN_ACTIVITY_FILE` takes precedence and applies to every socket. An `activity.toml` that is not a regular file, exceeds 8 KiB or does not parse still turns the feed on, with no data, so it fails closed. <!-- src/mux/home/activity.rs:43-84 -->

The JSON file must be a regular file (not a link) of at most 64 KiB with exactly three members. A fresh observation uses a Unix timestamp in seconds (`observed_at`), the exact socket path of the tmux server (`socket`), and a list of unique session/window pairs (`seats`) with nonnegative job counts up to 40. Session and window names are printable, up to 256 characters, and match the tmux session name and window name exactly. For example, the following snapshot is intentionally expired.

```json
{"observed_at":1,"socket":"/example/server.sock","seats":[{"session":"studio","window":"review","jobs":1}]}
```

An observation counts only if its socket matches the pane's server and it is at most 30 seconds old and not from the future. Unknown members, a duplicate pair or a count above 40 make the whole file invalid. <!-- src/mux/home/activity.rs:179-208 -->

### Combined state

- `state` combines evidence for `list`, `board`, `inbox`, `wait`, Home, the sidebar and the desk rail. Any active background work (`jobs` above 0) overrides an otherwise idle, unknown, working or done pane and makes it `working`. Blocked and down retain priority. While the feed is on, an `idle` pane without a fresh count for its window reads `unknown`. A count of 0 leaves `idle` unchanged. <!-- src/mux/home/activity.rs:86-156 -->
- `pane_state` preserves the terminal reading. Check `state_source` (`pane`, `report`, `background` or `activity`), `state_reason` (the detection rule, or `active_background_jobs`, `unmapped_worker`, `activity_unavailable`, `idle_title_without_empty_composer`), `activity_observed_at`, `job_count` and `activity_status` (`disabled`, `fresh`, `unmapped`, `unavailable`) for the reason. A missing count (`null`) is distinct from zero.
- A missing worker or unavailable feed vetoes an idle assignment: Flow places work only on a pane whose terminal and combined state are both idle and whose feed is either off or fresh with zero jobs. A title without a matching ready prompt is inconclusive (`unknown`). In Codex, a scroll marker such as `↓ Back to bottom` or `↓ Bottom` means you may be reading an old question. Without a current signal KOVAN reports `unknown` (`codex_scrolled`). A working title still means `working`, and `Action Required` means `blocked`. If a complete question appears below the return-to-bottom marker, Codex still needs your answer (`blocked`). Return to the bottom to see the current prompt. A missing or stale feed cannot authorize work. <!-- src/mux/machines.rs:205-214, src/detect/mod.rs:345-408 -->
- `roster --local --json` additionally reports unregistered local windows named with a T, number, hyphen and codename. They have `registered=false` and `agent_ready=false`. The optional `codename` in `list` is the same display label, taken from such a window name. It grants no rights.
- `list` and `inbox` use the current session unless selected explicitly. `inbox --all --stale` shows pending handoffs at least four hours old. The age in milliseconds and the `needs_review` flag are advisory. KOVAN never silently deletes or accepts an old request.

### In the rail

A row with background work shows a `N JOB` or `N JOBS` badge (`N◆` when the rail is narrow). For a recognized agent, `◇` before the label marks a window missing from a valid feed (unmapped), `?` before the label marks an unavailable feed, and `?` after the label marks an idle title without a confirmed empty composer. The bottom line explains the selected marker. <!-- src/mux/home/desk.rs:318-350, src/rail.rs:270-520 -->
