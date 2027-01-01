[KOVAN](../README.md) / [Documentation](../README.md#documentation) / [Getting started](getting-started.md)

# The desk

> [!IMPORTANT]
> **Shared tmux server?** Use `kovan desk` to monitor without attaching a client. Some older builds need `kovan -S /absolute/socket desk --groups teams.toml --monitor` with your own paths.

`kovan desk` lists agent states across a tmux server. Search with **/**, navigate with the arrow keys and press **q** to exit. The monitor never attaches a client, changes focus or forwards input.

**Interactive layout.** On a personal server, `kovan desk --interactive` adds a live terminal to the right of the list. Select a pane to switch the terminal without moving the rail.

```text
┌─────────────────────────────┬────────────────────────────────────────┐
│ ⬢ KOVAN   4 panes           │                                        │
│▍ Frontend                 2 │                                        │
│▌▶ design       ● NEEDS YOU  │  the selected pane, live               │
│   docs         ●      DONE  │  (interactive mode only)               │
│▍ Backend                  2 │                                        │
│   api-tests 1 JOB ● WORKING │                                        │
│   shell 4      ●     SHELL  │                                        │
│ Enter Open F9/F10 ? Keys    │                                        │
└─────────────────────────────┴────────────────────────────────────────┘
```

**▌** marks the rail selection. **▶** marks the pane shown on the right. A group heading shows its pane count. A **JOB** badge counts background jobs reported by an [activity feed](cli.md#activity-and-the-read-only-desk).

## Which desk do I want?

| You want | Command | Notes |
| --- | --- | --- |
| One rail across the sessions of one tmux server, read-only | `kovan desk` | Uses the `default` tmux server unless you pass `-L` or `-S` |
| The same, and type on the right | `kovan desk --interactive` | Only on a personal server. Refused on a socket managed by an activity feed |
| The same rail, read-only, for a named server | `kovan -L kovan desk` | `kovan` is the server used by `kovan start` |
| Start on a particular session | `kovan -L kovan -t studio desk` | The rail still lists every session on that server |
| The rail ordered and labelled by team | `kovan desk --groups teams.toml` | See [Groups file](#groups-file) |
| One rail across several machines | `kovan desk --machines machines.toml` | See [Machine desk](#machine-desk) |
| Watch without a terminal on the right | `kovan -S SOCKET desk --groups FILE --monitor` | See [Read-only monitor](#read-only-monitor) |

Home opens a monitor for shared servers at any width. The `kovan` and `kovan-demo` servers open directly for typing unless an activity feed manages their socket.

## Start a desk

Requirements:

- A regular terminal, **outside tmux**. Desk refuses to nest inside another tmux client.
- For the interactive layout, allow at least **60 columns**. The rail takes a third of the width, between 21 and 38 columns.
- At least one live pane on the server. The desk opens on the active pane, or the first live pane.
- No other desk of yours on the same tmux server. A second one fails with `A KOVAN desk is already open for this server`.

```sh
kovan desk
kovan -L kovan desk --groups teams.toml
kovan -S /path/to/socket desk
kovan -L kovan desk --interactive --groups teams.toml
```

Keep the options in this order.

The interactive desk uses a temporary tmux server. Its pane view leaves the source size and selection alone. In whole-window mode the client requests `ignore-size`. A first or last client can still affect the window size. Closing the desk leaves the source session running.

The terminal's window title names the pane on the right, for example `KOVAN • Desk — studio / api-tests`, and changes when you switch. The part before the dash stays the same: `KOVAN • Desk`, or the value of the environment variable `KOVAN_DESK_TITLE`. This applies to `--interactive` and `--operator`.

The desk replaces a title set by its launcher. If your launcher looks for an open desk by window title, for example `wmctrl -a 'KOVAN • Teams'`, start the desk with `KOVAN_DESK_TITLE='KOVAN • Teams'` so the window keeps that name. Without it the window is renamed `KOVAN • Desk — …` and the launcher no longer finds it. Details and an example are under [window title](cli.md#desk).

| Mode | Right side | Typing on the right |
| --- | --- | --- |
| `kovan desk` | Rail only, regardless of other clients | No input to the source |
| `kovan desk --interactive` | Selected pane by default | Goes to that pane |

`--interactive` is refused with `Managed desks are read-only. Use the authorized input client.` when an [activity feed](cli.md#activity-and-the-read-only-desk) manages the source socket.

## Use the desk

### Why are there two lists?

By default, `kovan desk --interactive` shows one list on the left and just the chosen pane on the right. The shared window keeps its sidebar for everyone else. The right side omits the source status bar and stays on your pane when someone else changes the selection. It needs tmux 3.7 or newer and `synchronize-panes` off. If the first view is unsafe, KOVAN explains why and returns to your terminal.

**Check the prompt before typing.** The desk follows the pane. When an agent exits, the shell behind it can run the next line you meant for the agent.

A small desk crops the pane to keep the cursor visible. When the top or left edge is out of view, KOVAN stops forwarding mouse reports to the program. You can still click the rail. See [Independent keyboard view](cli.md#independent-keyboard-view) for history keys, mouse support, and how the view filters links and clipboard requests.

To see other splits, press **F9**, select a row and press **w**. The whole window opens, including its sidebar if it has one. Press **F9** then **w** again to return to one pane. The operator desk always uses a whole window.

Press **F9** to give the left list the keyboard. It keeps the keys until you press **F10** to return to the terminal or open a row with **Enter** or a click. Before typing, check which pane is active on the right.

To stop new windows in the `garden` session on server `two` from opening a sidebar, use KOVAN's own tmux client. [Label a pane](#label-a-pane) says how to find its path:

```sh
core="/home/you/.local/lib/kovan/tmux"
"$core" -L two set-option -t garden @kovan-window-sidebar off
```

Use your server and session names; `-L` names the server. This leaves existing sidebars in place. To close one, focus that sidebar and press **q** outside search. Everyone sharing that window sees it close. On the far left, **q** closes the desk instead.

### Local operator keyboard

For a dedicated operator installation, the owner can grant keyboard access to one exact managed socket. Save an owner-only regular file at `PREFIX/lib/kovan/operator.toml` with mode `0600`. Use the socket path from the activity configuration. A group list or activity report cannot grant input.

```toml
socket = "/absolute/path/to/your/socket"
keyboard = true
```

Run `kovan -S /absolute/path/to/your/socket desk --operator --groups teams.toml` outside tmux. The initial focus is on the list to protect existing drafts. Click a pane or press **Enter** to type on the right. **F9** returns to the list. **F10** focuses the current terminal. Other clients sharing that session can see focus changes.

Only use this on a trusted local account. The grant applies to the whole socket. It changes nothing for an ordinary `desk`, `--monitor`, `--interactive` and the policies of SSH machines.

#### Take the right away again

Since 0.9.0-alpha.25 KOVAN looks at the file once a second for as long as the terminal is open, and not only at launch.

- **To end it,** remove the file or write `keyboard = false` into it. The open terminal closes by itself and says why. That takes one to two seconds when the file says no, and a few seconds when the file is gone, is not valid or is not private any more.
- **To change the file and go on typing,** write the new one beside it, with mode `0600`, and lay it over the old one: `mv operator.toml.new operator.toml`. Do not take the old one away first: a few seconds without a file are a no.
- **What goes on:** the session and the programs in it. KOVAN closes this one terminal, and no session and no server. If you were typing when it closed, look at the last line and at what came last before you send it again.
- **Then** the list says `Terminal ended. Close: F9, then q`. Press **F9**, then **q**.

In `desk --interactive` the whole window, which **F9** then **w** opens, closes in the same way when `activity.toml` begins to name that server, or is not valid any more. The view of a single pane asks before each key instead, and ends at the next one.

Behind `su` to another account KOVAN cannot open your terminal a second time, so some things are as with tmux alone. On Linux a server that stood still while the right went has answered again each time. On a Mac this has not been tried behind `su`; with tmux alone such a server has stayed silent there. Log in to that account itself, in a terminal of its own, and open the desk there.

When tmux stands still while the right goes, and goes on again in that moment, KOVAN can ask in the last row: `Type 4821 to leave`. The digits are new each time. Wait a moment, type the four digits that stand there and press **Enter** at once. If your prompt is back before that, leave the **Enter** out: it would go to what stands there now. Without the digits the prompt comes back after about 30 seconds without a key, and each key begins them anew. In 0.9.0-alpha.25 only waiting helps.

A desk that an older KOVAN has opened looks at the file at launch only, also when you have updated since. End that desk before you take its right away.

The file is a rule among people who share this account and no wall: whoever can log in there can type with tmux alone.

#### Count the attached terminals

```sh
kovan -S /absolute/path/to/your/socket desk --clients
```

It says how many terminals are attached to this server now, in every session and also those that only look. For the server of `kovan start`, write `kovan -L kovan desk --clients`. It counts terminals and not people: one person can have several open. What each answer means stands in the [CLI reference](cli.md#desk---clients).

**A zero does not say that nobody can type there.** The view of a single pane is not counted; it asks for the right before each key. Nor is a terminal that somebody has suspended; it can come back.

### Keys on every desk

| Key | Where | Action |
| --- | --- | --- |
| **F9** | Anywhere | Focus the rail |
| **F10** | Anywhere | Focus the terminal on the right |
| **Ctrl-]** | Single pane | Close the desk. To send this key to the program, switch to the whole window with **F9** then **w** first |
| **w** | Personal rail, outside search | Switch between the selected pane and its whole window |
| **↑ ↓** or **j k**, mouse wheel | Rail | Move the selection |
| **Enter** or click a row | Rail | Show that pane on the right and focus it |
| **/** | Rail | Search group names, labels and states. **Esc** clears |
| **r** | Rail | Refresh now |
| **q** or **Ctrl-c** | Rail | Close the desk. When you came from Home, you return to Home |

The full list, including paging and text size, is in [Keyboard reference](keyboard.md#desk-rail).

The rail refreshes every two seconds. In pane view the program receives **Ctrl-b**. For tmux shortcuts, switch to the whole window first. To close either view, press **F9** then **q**. The desk's private server has no prefix of its own.

Things to know:

- In whole-window mode, other clients can see changes to the source selection. A personal whole-window attachment requires `detach-on-destroy` set to `on`.
- A pane in copy mode cannot be opened. If the source pane enters copy mode while you are viewing it alone, the desk closes. Leave copy mode at the source, then reopen the desk.
- If the selected pane ends in pane view or the attached client exits in window view, the local desk closes. If the server stops responding, use **Enter** on the rail to reopen a pane after recovery. The machine desk keeps its rail instead, and you choose another row explicitly. Neither desk moves your keystrokes to a different pane by itself.
- The groups file is read once when the desk starts. Reopen the desk after editing it.

## States

Every rail row ends with a state. Sidebar and Home use the same states, with the same meaning.

| State | Meaning | What to do |
| --- | --- | --- |
| **WORKING** | The agent reported activity, or its screen matches an activity rule | Leave it alone |
| **STANDBY** | A ready signal matched: the agent is waiting for a new prompt | Give it work |
| **STANDBY ✎** | It is ready, and a line that nobody has sent stands in its input box. In a narrow column **DRAFT** | Send the line or delete it. Until then KOVAN sends nothing there |
| **BACKGROUND** | The turn is over, and work or a watcher goes on in the background | Leave it alone |
| **WAITING** | It is at work, and waits for its own background agents, or has reported that it waits | Leave it alone |
| **DONE** | The agent reported completion, or the screen shows an explicit completion marker | Review the result |
| **APPROVAL** | It asks for a permission | Open it and decide |
| **NEEDS YOU** | It wants an answer, a choice or an approval; which one, the screen does not say for sure | Open it and answer |
| **TURN FAILED** | It rests, and its last turn ended at an error, for example at a limit or a login. Today KOVAN sees that for Claude Code | Open it and read the error; ask again and it goes on |
| **UNKNOWN** | A recognized agent, but its state could not be established: copy mode, an unreadable screen or no matching rule | Open it and look |
| **SHELL** | No known agent was identified in the pane | Nothing, or [label the pane](#label-a-pane) if an agent runs behind a wrapper |
| **DOWN** | tmux kept the pane after its process exited | Restart or close it |
| **STALE** | The desk reads every session in parallel within 2 s; this session did not answer in time, so its rows are its last good read | Wait for the next refresh, or look at that session's server |

How a state is chosen, in order:

1. A pane whose process exited and that tmux retained is **DOWN**.
2. A fresh report from `kovan report AGENT STATE`, run inside that pane, wins for 30 seconds. Only a report of `idle` or `done` does not, while a line that nobody has sent stands in the input box.
3. Without a fresh report, a pane in copy mode is **UNKNOWN** (or **SHELL** if no agent is known).
4. Otherwise KOVAN reads the visible screen of a recognized agent and applies its detection rules.
5. If an [activity feed](cli.md#activity-and-the-read-only-desk) is configured, background jobs for the pane's window turn any state except **NEEDS YOU**, **APPROVAL** and **DOWN** into **BACKGROUND** (**WORKING** stays, and JSON says `working` for both), and a **STANDBY** pane without a fresh entry in the feed becomes **UNKNOWN**.

Markers in the rail, for a recognized agent: `◇` before the name means the feed has no entry for its window, `?` before the name means the feed is unavailable or stale, and `?` after the name means an idle title without a confirmed empty composer. The bottom line explains the selected marker.

### What an agent asks

When you select an agent that needs you, its question stands in the two rows below the list: the command that it wants to run, or the sentence that it wants an answer to. So you know whether it is worth a look before you open it. The row below them names where the keys lead when you have selected another agent than the one at the right: `↵ design  F10 api-tests`.

It is a shortened view for reading, `…` marks what is missing. Decide in the agent's own terminal, where all of it stands. `Asks something. See its terminal` means that KOVAN could not read the words. The rows need a window of 21 rows or more. On another computer they need a KOVAN there that knows [`kovan question`](cli.md); its words are read again every ten seconds.

The [read-only monitor](#read-only-monitor), which may hang on a wall, says only that an agent asks something, and none of its words.

A state is a navigation hint. It does not prove that work succeeded, and a quiet shell is not proof of completion. The machine desk adds **OFFLINE** for a machine that could not be reached, and says *No panes* for one that was reached and has none.

### Label a pane

If an agent runs under a wrapper that hides its process name, set the provider and a label on the pane before launching it.

Use the tmux that came with your KOVAN. Run `kovan doctor`, by its whole path if the word `kovan` starts another copy. If it ends with `Runtime ready`, the path beside **Core** is that tmux. Put the whole path between the quotes, once in each terminal:

```sh
core="/home/you/.local/lib/kovan/tmux"
"$core" set-option -p @kovan-agent codex
"$core" set-option -p @kovan-name reviewer
```

The path does not choose the server. Inside a `kovan start` session the command goes to the server of that session. On your own tmux server, use its client instead. [Why an older client can report `server exited unexpectedly`](troubleshooting.md#session-and-target-errors)

Remove them when you switch tools: `"$core" set-option -pu @kovan-agent` and `"$core" set-option -pu @kovan-name`.

## Groups file

A groups file arranges the rail into named teams without renaming, moving or restarting anything. It is TOML with one `[[group]]` table per group.

| Key | Required | Meaning |
| --- | --- | --- |
| `name` | Yes | Heading shown in the rail. Must be non-empty, unique in the file and free of control characters |
| `session` | Yes | Exact tmux session name to take panes from |
| `windows` | No | Exact tmux window names, in display order. Omit to take every remaining pane of the session |

Any other key is rejected. The file must be at most 256 KiB.

### Full example

```toml
# teams.toml: keep it outside the project if names are private.

# Two windows of the "studio" session, design first.
[[group]]
name = "Frontend"
session = "studio"
windows = ["design", "accessibility"]

# Named windows of the same session.
[[group]]
name = "Backend"
session = "studio"
windows = ["api", "tests"]

# Everything left in "studio": shells, scratch windows.
[[group]]
name = "Studio, other"
session = "studio"

# A whole second session under one heading.
[[group]]
name = "Release"
session = "release"
```

```sh
kovan -L kovan desk --groups teams.toml
kovan -L kovan home --groups teams.toml --json
```

- `kovan -L kovan home --groups teams.toml --json`: check the grouping once, as JSON

Matching rules:

- Groups are applied in file order. Each pane appears once, in the first group that matches it.
- `windows` matches the window **name**, not its index. Panes are ordered as the names are listed.
- A group with no `windows` takes all panes of its session that earlier groups did not take.
- A group that matches no pane is hidden.
- Panes that no group matches are still listed, under their session name.

If the file is invalid, the desk does not start and prints one of the errors in [Troubleshooting](troubleshooting.md#groups-file-errors).

## Machine desk

`kovan desk --machines FILE` shows one rail across several endpoints: local tmux servers, Unix sockets and SSH hosts listed in a machines file. The rail groups rows as `machine · session`. An unreachable machine stays listed as **OFFLINE**. Add `--mesh` to append a read-only roster from an installed `mesh-list` command. Roster rows cannot be opened.

```sh
kovan desk --machines machines.toml
kovan desk --machines machines.toml --mesh
```

Each `[[machine]]` entry defaults to monitoring. Set `input = true` only for a personal endpoint where you intend to type. Managed endpoints always refuse interactive joins.

## Read-only monitor

```sh
kovan -S /path/to/socket desk --groups teams.toml --monitor
```

The monitor shows the grouped rail for one server without attaching a terminal on the right, for example on a wall display that should never accept typing. It needs `-S` with a socket path and a groups file, in this order. It does not need 60 columns and takes no desk lock. Selecting a row does not open it. Search, scrolling, **r** and **q** work as usual, and the bottom line reads *Read only*.

The plain `kovan desk` shows the same rail and keeps a single-desk lock.

## Related

- [Keyboard reference](keyboard.md) for every key on every screen
- [Workflows](workflows.md) for running tasks across the panes you see in the rail
- [Troubleshooting](troubleshooting.md#the-desk-does-not-start) when the desk refuses to open
