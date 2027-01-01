# Desk

**All agents of a server on the left, one live terminal on the right.** You go from one to the next, and no pane is moved for it.

```text
┌──────────────────────────┬─────────────────────────────┐
│ ⬢ KOVAN   4 panes        │                             │
│▌▶ design      ● NEEDS YOU│  the chosen pane, live      │
│   docs        ●      DONE│                             │
│   api-tests   ●   WORKING│                             │
└──────────────────────────┴─────────────────────────────┘
```

## See it

From a terminal outside tmux:

```sh
kovan -L kovan desk
kovan -L kovan desk --interactive
```

The first only watches. The second has the terminal on the right, and you type in it as always. It needs at least 60 columns.

| Key | What it does |
| --- | --- |
| **F9** | to the list |
| **F10** | to the terminal |
| **/** | search |
| **Enter** | show the chosen pane on the right |
| **n** in the list, with `--interactive` | start Claude Code or Codex beside the chosen pane |
| **q** in the list | close the desk. The agents go on |

## Sidebar or desk?

The [sidebar](sidebar.md) sits in one session, for the person who works there. The desk stands beside all sessions, for the person who looks after them. With `--machines` it stands beside [several computers](machines.md).

## What it does not do

- **Watching never types and never moves the focus of others.** With `--interactive` a change of the pane changes the active window of that session, also for whoever looks at it.
- **Your keys never go to another pane by themselves.** When the terminal on the right ends, the desk closes, or waits for your choice.
- **One desk for one server.** A second one says that the first is open.
- **It is not remembered.** The desk is a view. What you keep is the server behind it.

Groups, titles and the rights of an operator are in the [long page](../desk.md).

<!-- made by scripts/docs-graph.py -->

## Near it

- It shows: [Agent state](agent-state.md). Works, needs you, done, on standby, down or unknown, always with the reason for it.
- It opens: [Server and session](server.md). The tmux server that owns your terminals. They live on when the window closes.
- It reads: [Snapshot](snapshot.md). All panes of a server in one reading, as JSON: who it is, its state, why, and when it was read.
- Part of it: [Machines](machines.md). Agents on other computers over SSH, only on the computers that you have named.

| | |
| --- | --- |
| **Commands** | [`kovan desk`](../cli.md#desk) |
| **Settings** | [`KOVAN_DESK_TITLE`](../settings.md) |
| **Pane options** | [`@kovan-copied`](../settings.md#pane-options) · [`@kovan-copied-as`](../settings.md#pane-options) · [`@kovan-copies`](../settings.md#pane-options) · [`@kovan-look`](../settings.md#pane-options) · [`@kovan-title`](../settings.md#pane-options) |
| **Go deeper** | [The desk](../desk.md) |
| **In the code** | [`src/mux/attached.rs`](../../src/mux/attached.rs) · [`src/mux/copies.rs`](../../src/mux/copies.rs) · [`src/mux/home/desk.rs`](../../src/mux/home/desk.rs) · [`src/mux/paint.rs`](../../src/mux/paint.rs) · [`src/mux/past.rs`](../../src/mux/past.rs) · [`src/mux/typed.rs`](../../src/mux/typed.rs) |
| **Proved by** | [`beside.py`](../../tests/beside.py) · [`copies.py`](../../tests/copies.py) · [`desk.sh`](../../tests/desk.sh) · [`desk_clients.py`](../../tests/desk_clients.py) · [`desk_grant.py`](../../tests/desk_grant.py) · [`desk_title.rs`](../../tests/desk_title.rs) · [`fresh_busy.py`](../../tests/fresh_busy.py) · [`half_picture.py`](../../tests/half_picture.py) · [`history_input.sh`](../../tests/history_input.sh) · [`last_keys.py`](../../tests/last_keys.py) · [`links.py`](../../tests/links.py) · [`long_lines.sh`](../../tests/long_lines.sh) · [`look.py`](../../tests/look.py) · [`own-window.sh`](../../tests/own-window.sh) · [`past.py`](../../tests/past.py) · [`paste_behind.py`](../../tests/paste_behind.py) · [`person.py`](../../tests/person.py) · [`person_agent.py`](../../tests/person_agent.py) · [`readonly.sh`](../../tests/readonly.sh) · [`server_stands.py`](../../tests/server_stands.py) · [`slow_keys.py`](../../tests/slow_keys.py) · [`slow_terminal.py`](../../tests/slow_terminal.py) · [`still_server.rs`](../../tests/still_server.rs) · [`suspended_view.py`](../../tests/suspended_view.py) · [`unread_view.py`](../../tests/unread_view.py) · [`way_out.py`](../../tests/way_out.py) |

[Map of KOVAN](README.md)

<!-- end -->
