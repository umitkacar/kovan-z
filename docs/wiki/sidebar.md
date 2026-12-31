# Sidebar

**A narrow list on the left of a window: every pane of the session, its [state](agent-state.md), and one key to go there.** It is a pane like any other, so it works wherever tmux works.

## See it

In a session of `kovan start` it is there already. In your own tmux:

```sh
kovan open
```

| Key | In the sidebar |
| --- | --- |
| **Tab** | from the sidebar back to the terminal you came from |
| **↑ ↓**, **Enter** | choose a pane, go there |
| **/** | search |
| **n** | only what needs you |
| **?** | all keys |
| **q** or **Esc** | close the sidebar, nothing else. While you search, Esc ends the search first |

Without the sidebar, `kovan next` goes to the next pane that needs you, then to one that is done.

Move a window to another session with `tmux move-window` and its sidebar lists the panes of the new session. This also works when the old session loses its last window. If you share the window with `tmux link-window`, the sidebar stays with its current session as long as the window belongs to it.

When you leave the last shell of a window with `exit`, its sidebar stays, and you can go on from there. Once nobody looks at that window, the sidebar ends by itself after one to two minutes, and the session with it when nothing else is open there. In a session of your own tmux it never does that. The last sidebar of a server stays while a [layout is kept](checkpoint.md), for example that of an agent.

## What a row says

The name of the pane and its state, in one word and a colour. **NEW RESULT** (**NEW** in a narrow sidebar) marks work that ended while you were elsewhere. Above the agents stand the windows of the session: a click goes there. The last row speaks up when the [layout is not saved](checkpoint.md).

## Names

KOVAN finds the agent by its process, on Linux also one that is a script in Python. When a wrapper hides it, say it yourself.

Use the tmux that came with your KOVAN: `kovan doctor` shows its path beside **Core**. Put it between the quotes. [Step by step](../terminal-guide.md#start-with-the-terminal-you-know)

```sh
core="/home/you/.local/lib/kovan/tmux"
"$core" set-option -p @kovan-agent codex
"$core" set-option -p @kovan-name reviewer
```

On your own tmux server, use its client instead. [Why an older client can report `server exited unexpectedly`](../troubleshooting.md#session-and-target-errors)

From outside the pane, or for a program, [`kovan name PIN TEXT`](../cli.md#name) gives the same name and refuses what cannot be one.

## What it does not do

- **It types nothing into a pane.** A click or Enter moves the focus and that is all.
- **It does not come back by itself.** Closed is closed. `kovan open` brings it back.
- **It shows one session.** For a whole server take the [desk](desk.md), for several computers [machines](machines.md).
- **Others see the change of focus,** when they look at the same session: tmux has one active window for all.

<!-- made by scripts/docs-graph.py -->

## Near it

- It runs on: [Server and session](server.md). The tmux server that owns your terminals. They live on when the window closes.
- It shows: [Agent state](agent-state.md). Works, needs you, done, on standby, down or unknown, always with the reason for it.
- It shows: [Task board](board.md). A title and a lane for each pane, apart from what its agent does right now.
- It leads to: [Attention](attention.md). Who needs you now, in one list, and a command that waits until it is so.

| | |
| --- | --- |
| **Commands** | [`kovan open`](../cli.md#open) · [`kovan next`](../cli.md#next) · [`kovan list`](../cli.md#list) · [`kovan name`](../cli.md#name) |
| **Settings** | [`NO_COLOR`](../settings.md) |
| **Pane options** | [`@kovan-sidebar`](../settings.md#pane-options) · [`@kovan-sidebar-pid`](../settings.md#pane-options) · [`@kovan-name`](../settings.md#pane-options) · [`@kovan-window-sidebar`](../settings.md#pane-options) · [`@kovan-sidebar-width`](../settings.md#pane-options) |
| **Go deeper** | [Terminal guide](../terminal-guide.md) · [Keyboard reference](../keyboard.md) |
| **In the code** | [`src/sidebar.rs`](../../src/sidebar.rs) · [`src/detect/memory.rs`](../../src/detect/memory.rs) · [`src/rail.rs`](../../src/rail.rs) · [`src/watch.rs`](../../src/watch.rs) · [`src/zoom.rs`](../../src/zoom.rs) · [`src/raw.rs`](../../src/raw.rs) · [`src/mux/workspace/lonely.rs`](../../src/mux/workspace/lonely.rs) · [`src/mux/name.rs`](../../src/mux/name.rs) |
| **Proved by** | [`experience.py`](../../tests/experience.py) · [`terminal_gone.py`](../../tests/terminal_gone.py) · [`sidebar_hint.rs`](../../tests/sidebar_hint.rs) · [`sidebar_race.sh`](../../tests/sidebar_race.sh) · [`window_sidebar.sh`](../../tests/window_sidebar.sh) · [`moved_sidebar.sh`](../../tests/moved_sidebar.sh) · [`open_all.sh`](../../tests/open_all.sh) · [`lonely_sidebar.sh`](../../tests/lonely_sidebar.sh) · [`pane_name.sh`](../../tests/pane_name.sh) |

[Map of KOVAN](README.md)

<!-- end -->
