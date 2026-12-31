[Türkçe](tr/settings.md)

# Settings

KOVAN has one small file of yours, for [what it may do](#what-kovan-may-do). For everything else it reads the variables below when a command begins, and keeps its marks in tmux. The [documentation graph](wiki/README.md) checks the names on this page against the program: a setting that is missing here fails the tests. What is said about them was read by the people who built it.

## For every day

| Variable | Values | What it changes |
| --- | --- | --- |
| `KOVAN_LANGUAGE` | `en`, `tr` | The language of the screens, before your lasting choice with [`kovan language`](cli.md#language). With neither they are in English, also on a system in another language. JSON is the same in both |
| `KOVAN_CHECKPOINTS` | `off` | A sidebar opened with it does not [save the layout](wiki/checkpoint.md) by itself. Saving by hand still works |
| `KOVAN_HANDOFF_EXPIRE_HOURS` | `1` to `8760`, else 72 | After so many hours an open [handoff](wiki/handoff.md) cannot be accepted any more. It stays in the history |
| `NO_COLOR` | anything but empty | Every screen without colours |

## What KOVAN may do

`kovan settings` shows three switches, `worktrees`, `links` and `clipboard`, and who decides about each. All start at `forbidden`; what the first two allow is on the page of [worktrees](worktrees.md), and the third lets [what is copied in a pane](cli.md#settings) reach the terminal that shows it. They stand in `~/.config/kovan/settings.toml`; [the command](cli.md#settings) says how the file is read and how the owner of a computer locks them.

| Variable | Values | What it changes |
| --- | --- | --- |
| `KOVAN_WORKTREES`, `KOVAN_LINKS`, `KOVAN_CLIPBOARD` | `forbidden` | Forbids it for whatever runs with this variable. It can never allow: any other word forbids as well, and `kovan settings` says so |

`kovan settings` also shows the [Flow](flow.md) wake setting and its reason. Only the computer owner can enable `auto_wake` under `[flow]`. This build never wakes anyone automatically.

## For a desk and other machines

| Variable | Values | What it changes |
| --- | --- | --- |
| `KOVAN_DESK_TITLE` | text, at most 40 characters | The first part of the window title of a [desk](desk.md), for a launcher that looks for its window by title |
| `KOVAN_SSH_CONFIG` | absolute path | The SSH configuration that KOVAN gives to `ssh -F` for the computers of a [machines file](machines.md). `kovan remote` does not read it. Never one that somebody else has sent you, and not one inside the repository or the folder in which you stand: KOVAN refuses it. A home that is a repository counts when you stand right in it |
| `KOVAN_ACTIVITY_FILE` | absolute path | A file in which a program of yours reports [background work](cli.md#the-activity-feed). With it every server counts as managed: `kovan desk --interactive` is refused, and an agent at rest that is not in the file reads UNKNOWN. [More](troubleshooting.md) |
| `KOVAN_ASK_BY_PROGRAM` | anything | KOVAN asks a tmux server by itself, over its socket. With this it starts a tmux client for each question, as versions before 0.9.0-alpha.10 did. For a comparison, or when something stands between KOVAN and its core |

## Where files go

| Variable | Without it | What lies there |
| --- | --- | --- |
| `KOVAN_STATE_HOME` | `kovan/` in the folder of the next row | The same files, in this very folder and for KOVAN alone. For a program that keeps a KOVAN of its own beside yours: the shells below it keep their `XDG_STATE_HOME`. An absolute path: KOVAN refuses an empty or a relative one and writes nowhere |
| `KOVAN_SERVER_SOCKET` | the server with the name `kovan` | The socket of the server that KOVAN begins and calls its own, also with `kovan launch`. For a program that keeps a KOVAN of its own beside yours: it need not change `TMUX_TMPDIR` for the shells in it. An absolute path in a folder that is yours and that nobody else can write to; anything else is refused. `kovan check-up --json` names this variable and the one above in `places`: a KOVAN that does not would go to your own server without a word |
| `XDG_STATE_HOME` | `~/.local/state` | `kovan/`: the handoff journal, the checkpoints, the steps and claims of Flow, the list of open views. An absolute path, or it is ignored |
| `XDG_RUNTIME_DIR` | `~/.cache` | `kovan/`: empty folders that serve as locks, so that two starts do not run into each other. An absolute path, or it is ignored |
| `CLAUDE_CONFIG_DIR` | `~/.claude` | Nothing. It is Claude Code's own variable: KOVAN reads there which conversation is open in a pane, [to get it back](workspace-recovery.md#get-an-agent-back). An absolute path, or it is ignored |
| `CODEX_HOME` | `~/.codex` | Nothing. It is Codex’s own variable: KOVAN takes a conversation of Codex only from there, [to get it back](workspace-recovery.md#get-an-agent-back) |
| `TMUX_TMPDIR` | `/tmp` | A setting of tmux: the folder of its sockets, `tmux-UID/NAME`. KOVAN looks there for a [server](wiki/server.md) that is given with `-L NAME`. The folder has to be there: KOVAN refuses one that is gone, and an empty value. tmux alone takes `/tmp` then, and so another server, without a word |

## When you install or build

| Variable | Read by | What it changes |
| --- | --- | --- |
| `KOVAN_PREFIX` | the installers | Where KOVAN is [installed](install.md). Absolute, `~/.local` without it |
| `KOVAN_ARCHIVE_DIR` | the installer of a release, and `kovan update` | A folder with the downloaded files, for a computer without a network |
| `KOVAN_BUILD_REVISION`, `KOVAN_BUILD_ID` | the compiler | What `kovan --version` prints after the number |

## Files beside the program

Three files in `lib/kovan` belong to the owner of an installation, not to everyday use, and none of them is there at first: `activity.toml` ([background work](cli.md#the-activity-feed)), `operator.toml` ([a keyboard for one managed server](desk.md#local-operator-keyboard)) and `machine-operator.toml` ([the same across two hosts](machines.md#an-operator-desk-across-two-hosts)).

## Pane options

Marks that KOVAN keeps in tmux. Use the tmux that came with your KOVAN. Run `kovan doctor`, by its whole path if the word `kovan` starts another copy. If it ends with `Runtime ready`, the path beside **Core** is that tmux. Put the whole path between the quotes, once in each terminal. Then look at a mark:

```sh
core="/home/you/.local/lib/kovan/tmux"
"$core" -L kovan show-options -p -t %0
```

The path does not choose the server: `-L kovan` does, here and in the table.

**Yours to set**, from a wrapper script for example:

| Option | What it says |
| --- | --- |
| `@kovan-agent` | Which agent runs here: `claude`, `codex` and so on. It wins over what KOVAN sees by itself, and `kovan launch` writes it, too |
| `@kovan-name` | The name that the lists show for this pane |
| `@kovan-window-sidebar` | Set `"$core" -L kovan set-option -t SESSION @kovan-window-sidebar off` to stop opening a sidebar in each new window. After an update, run `kovan start SESSION` again. It renews KOVAN’s hook in its original slot. New sessions and older sessions without a hook use `after-new-window[5682]`. Personal and inherited hooks stay as they are. |
| `@kovan-sidebar-width` | Set a session’s preferred width in columns with `"$core" -L kovan set-option -t SESSION @kovan-sidebar-width 30`. Use a whole number from 12 to 65535. Missing or invalid values use the usual 26-column limit. The sidebar fits within 40% of the window where space permits. KOVAN uses the preference on opening and when resizing a standard two-pane window. A divider drag lasts until the next window width change. For example, a preference of 300 gives 73 columns in a window of 183. Reset with `"$core" -L kovan set-option -u -t SESSION @kovan-sidebar-width` |

After an update, `kovan open --all` checks all KOVAN windows on the current server (outside tmux, the server named `kovan`). Use `-L NAME` or `-S PATH` before `open` to choose a server. Add `-t SESSION` before `open` to limit the change to one session.

It replaces sidebars running another copy in place, keeping their width and the focus. With `@kovan-window-sidebar` set to `off`, it still refreshes existing sidebars but leaves bare windows alone. The counts are per window. Windows shared with a session outside the selection are excluded. Plain `kovan open` still only opens a missing sidebar in the current window.

The command leaves a sidebar alone when it cannot confirm which program is running. It also skips an old sidebar that has the keyboard in a window someone is viewing. Finish your search, move the focus to a working pane and run `kovan open --all` again.

**Written by KOVAN.** Read them if you like; change them with the command beside them, not by hand:

| Option | What it holds | Command |
| --- | --- | --- |
| `@kovan-task`, `@kovan-lane` | Title and lane of the [board](wiki/board.md) | `kovan task`, `kovan lane` |
| `@kovan-report`, `@kovan-report-owner` | A state that a program has reported, and which program | `kovan report` |
| `@kovan-hook`, `@kovan-timeline` | What the [agent's own hooks](live-events.md) have said | `kovan hook` |
| `@kovan-counted` | Time of the Claude Code `Stop` event that listed background tasks, in milliseconds since boot. Zero when the list was missing, empty or invalid. | `kovan hook` |
| `@kovan-begun`, `@kovan-begun-home` | The ID with which a window on another computer has begun this shell, and that it stands in the home folder instead | `kovan machine-begin` |
| `@kovan-sidebar`, `@kovan-session` | This pane is a sidebar, this session belongs to KOVAN | `kovan open`, `kovan start` |
| `@kovan-sidebar-pid` | The process ID of the sidebar. When another program takes over the pane, the old sidebar mark no longer hides it. | `kovan open`, `kovan start` |
| `@kovan-unsaved` | Why the layout of this session is not saved | `kovan checkpoints` |
| `@kovan-answered` | The last digit that a [view](cli.md#independent-keyboard-view) has given a question of this agent: which question, what the pane had written, when | `kovan machine-join … --answer` |
| `@kovan-saying` | A text is on its way into this pane, sent by `kovan say`: a chance word of that sending and when it began. It goes with the end of it, and counts for nothing after half a minute | `kovan say` |
| `@kovan-ends` | How the programs of this session have ended: `seen`, or `lost` when a signal has ended one | none |
| `@kovan-sample`, `@kovan-ending` | A pane of the demo, a demo that is closing | `kovan demo` |
| `@kovan-rang` | How often the bell of this window has rung, on a server that KOVAN has begun: the hook `alert-bell[5682]` counts | none |
| `@kovan-copied`, `@kovan-copies` | How often this pane has copied something, and all panes of the server together, on a server that KOVAN has begun with `clipboard` allowed: the hook `pane-set-clipboard[5682]` counts | none |
| `@kovan-copied-as` | The tmux buffer of the last copy of this pane, written by the same hook | none |
| `@kovan-look` | The colours of the window that shows this pane, `#text,#ground`, written by a view with `--look`. The bundled tmux answers a program that asks for its colours with them, while no attached terminal knows its own | none |
| `@kovan-title` | The window title of a desk, on the desk's own server | `kovan desk` |
