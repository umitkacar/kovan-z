[KOVAN](../README.md) / [CLI reference](cli.md) · [Türkçe](tr/workspace-recovery.md)

# Start a task and recover a workspace

## Preview a task

Run this from a regular terminal outside tmux. The first example uses a local shell and costs no model tokens.

```sh
kovan launch shell "$PWD" "Review the sidebar"
```

Check the program, directory and title. Press **Enter** once to launch or type **q** and press **Enter** to cancel. A new session on the personal `kovan` server opens with a sidebar. The shell example uses the task as a label and never executes the text. Detach with **Ctrl-b d**. To start a real provider, install and authenticate its CLI first, then choose one of the following commands.

```sh
kovan launch codex "$PWD" "Review the failing tests and explain the first failure"
kovan launch claude "$PWD" "Summarize the changes in this directory"
```

Claude and Codex receive the task as an initial prompt. They may use credits and can act under their existing permissions. Use a trusted directory and executable. Task text can appear in shell history, process arguments and tmux metadata. Keep secrets out. The limit is 120 printable characters. Leading dashes and trailing semicolons are rejected.

If a live Claude or Codex pane on the personal server is open in the chosen folder, in a folder inside it or in a folder that contains it, the preview names it with a warning: two agents in one folder can overwrite each other's files. Panes started by `kovan launch` carry `@kovan-agent`, so they are recognised whatever process name the agent shows. Enter still launches; q then Enter cancels.

An agent begins in the folder that you name, or not at all: whatever the name of the folder is, and also when the folder goes in that very moment.

The creation message confirms a new pane. Check the terminal for login, trust and approval prompts. Creation alone cannot confirm that an agent started work; `--wait` can. If attachment fails, check Home before retrying. Running the command again creates a separate session.

The task can stay away. The agent opens then and waits for you. `--session` gives the new session a name of 1 to 48 letters, digits, `-` and `_`; without it KOVAN makes one from numbers. A name that a session has already is refused, unless only KOVAN's own sidebar is left in that session. When the program ends at once, `--wait` takes its pane away; a window that you have opened in that session meanwhile stays.

```sh
kovan launch claude "$PWD" --session shop
```

## Know whether the agent has begun

```sh
kovan launch claude "$PWD" "Summarize the changes in this directory" --wait
kovan launch claude "$PWD" "Summarize the changes in this directory" --yes --wait --json
```

`--wait` looks at the new pane, types nothing into it and ends with one of these codes. It gives up after 60 seconds; choose another limit with `--timeout-ms N`.

| Exit | Outcome | Meaning |
| ---: | --- | --- |
| 0 | `begun` | The agent was seen at work, or its own [hook](live-events.md) recorded that it took the task. For `shell`: the shell runs |
| 3 | `needs_you` | It asks something first, for example whether to trust the folder. `--json` has the question as data |
| 1 | `ended` | The program ended. Its last line is shown |
| 124 | `not_known` | None of this was seen in time. The agent may still begin: look at the pane |
| 4 | nothing was started | You said no at the preview, or `--yes` found another agent in the same folder, inside it or above it |

An agent that rests is not called begun, since it rests before it has read the task, too. One without a task has begun as soon as it rests. An agent that is very quick can therefore end as `not_known` when no hook is set up.

`--yes` leaves out the question of the preview, for a script. Then nobody reads its warning, so another agent in the folder stops the start; `--shared` starts all the same. KOVAN never adds an option that lets an agent skip its own questions. With `--json --started` one more object comes first, as soon as the pane is there: `session`, `id`, `agent` and `"outcome":"started"`. So a program can show the terminal while the agent comes up. With `--json` alone standard output holds one object: `session`, `id`, `agent`, `task`, `state`, `outcome`, `question`, `last_line` and `elapsed_ms`. `task` is `null` without a task. The preview goes to standard error.

## Checkpoint a workspace

On a personal server, save the current layout **before** losing the session. The following example uses a fresh session name and a unique checkpoint label.

```sh
kovan -L kovan start --detach studio
kovan -L kovan -t studio save-workspace before-review
```

KOVAN stores a private JSON file under `$XDG_STATE_HOME/kovan`, falling back to `~/.local/state/kovan`. It stores directory paths, window names and indices, pane layout and selection, sidebar presence, task labels and manual lanes. The file is plaintext. A second small file beside it, `workspace-v1-NAME.agents`, says in which panes Claude Code or Codex ran and whether another one of its kind sat in the same folder. It also keeps the number of a conversation, when that is certain: for a Claude Code the one that was open, for a Codex the last one that was written in there. It holds nothing of a command line and no word of a conversation. A save refuses to overwrite an existing checkpoint. Use a new name after changing the layout. Beside an automatic save it also says on which computer and in which of its runs it was made, as two hashes: a [layout is offered](#after-a-crash) only where its server is known to have ended.

## Automatic checkpoint

Set `KOVAN_CHECKPOINTS=off` before opening a sidebar to disable automatic
saves. For example, run `KOVAN_CHECKPOINTS=off kovan -L kovan start --detach studio`.
An already running sidebar keeps its original environment. Close it and use
`KOVAN_CHECKPOINTS=off kovan -L kovan -t studio open` to reopen it with saving
disabled. Opening a new sidebar without the variable enables saving again,
even if that server started with the switch off. Manual `save-workspace` and
recovery still work. The switch controls saving only. It does not change
retention for the current socket.

While a session has a sidebar, its first sidebar (the one in the lowest-numbered window that has one) keeps an automatic checkpoint of that session in the same private directory. It checks at most every 30 seconds and replaces the file atomically when the layout, a directory, a task label or a lane changed, so a server crash loses at most the last 30 seconds of changes while checkpoints succeed. The save goes on beside the list of the agents, and a busy disk does not hold the sidebar up. A folder that was removed is saved with its path, a line break in a task or label becomes a space, a window name or task that recovery could not take is shortened, and a lane that KOVAN does not know is left out; none of them stops the save of the others. A checkpoint that cannot be taken at all (for example a full disk, more than 64 windows, or a server so busy that its answer is not whole) is tried again 30 seconds later; the last good one stays. The last row of every sidebar of the session then reads **Not saved**: at once while there is no checkpoint yet, otherwise after the second failure in a row, or when a save has not come back for a minute. A renamed session moves to a file under its new name; the file under the old name is removed unless another session of the server has taken that name. A checkpoint file that disappears while its session lives is written again at the next check.

Each tmux server writes under its own name, `auto-HASH-START-PID-SESSION`. The hash identifies the socket path. The start time and process ID distinguish servers, so a new server never overwrites an earlier server’s save. When `kovan start` opens the first session on a new server, it first [offers](#after-a-crash) that session’s layout. It prints up to eight recovery commands with their ages, starting with the most recent servers. If there are more, the last line shows how many were omitted and gives the `kept --json` command for this socket. The list shows the latest recoverable layout for each session name. With `--detach` the hints appear immediately on standard error. Otherwise they appear once you detach. A recovery command looks like this.

```sh
kovan -S SOCKET recover-workspace auto-1a2b3c4d-1766000000-4242-main recovered
```

A successful recovery retires the automatic checkpoint it used, unless a folder was missing or a pane closed at once. The same first start of a new server keeps the checkpoints of the three most recent earlier servers per socket and any checkpoint younger than a week; older ones, and partial files older than an hour, are removed. A later `kovan start` on that server removes nothing. Names starting with `auto-` are reserved: `save-workspace` refuses them.

The same limits as a manual checkpoint apply.

To see it for a whole server, with the reason:

```sh
kovan -L kovan checkpoints
```

```text
studio: saved, last change written 12 min ago
review: NOT SAVED: more than 64 windows, last change written 3 h ago
notes: NOT SAVED: no sidebar is open in it
```

An age of hours is no fault: the file is only written when something changed. A sidebar of an older KOVAN gives no reason; close it and open it again after an update. A sidebar with `KOVAN_CHECKPOINTS=off` is named here as switched off; its own last row stays as it is.

## Inspect and clean automatic checkpoints

Run cleanup only where the servers run, from the same account, machine and
PID namespace. If a container or another machine shares this state folder,
its running server can look like a stopped server here. Do not apply cleanup
to a shared folder.

Each command uses the private state directory across **all** local sockets.
Starting a server never triggers this cross-socket scan. The summary shows
a file count, total bytes and the oldest file age in seconds. It omits
paths, session names and contents.

```sh
kovan checkpoints
kovan checkpoints --clean
```

The first command counts automatic files, including partial writes and the small files beside the checkpoints. The
second previews the eligible subset. To remove that subset, explicitly run
`kovan checkpoints --clean --apply`. The command checks eligibility again
on each invocation, so the count can change between preview and removal.
Unlike startup pruning, explicit cleanup can remove even the last saved
layout of a socket. The preview counts affected sockets by their stored
socket hashes. Partial writes do not count as saved layouts. If cleanup
stops partway through, the error reports how many files it removed.

Completed checkpoints must be older than seven days and partial files older
than one hour, measured from the last modification. Both require evidence
that the recorded server is gone. A PID still in use, even if reassigned, or
an inconclusive process check keeps the file. A file modified before its
recorded server start is also kept. Cleanup treats a name in the exact
`auto-HASH-START-PID-SESSION` format as automatic, even if someone manually
chose that name in an older version. See [checkpoint privacy](../SECURITY.md#checkpoint-privacy).

## After a crash

Type what you always type. When the server of the session has gone and its layout was kept, `kovan start` asks before it opens anything:

```text
The last "main" is not running any more. Its layout was kept: 3 windows, 7 panes, saved 2 min ago.
Later changes are not in it. Shells only: no program and no agent is started.

  Enter  bring it back
  n      begin empty
```

- **Enter** rebuilds the layout under its own name and opens it. When a folder is gone or an agent sat there, KOVAN shows the lines first and waits for one more Enter, since the session covers the screen. Ctrl-C there leaves the layout standing and does not open it.
- **n** opens an empty session as before. The kept layout stays, and its command is printed when you leave.
- **Ctrl-C** starts nothing. The next `kovan start` asks again.

While the question stands no session is open, so nobody else waits for your answer and Ctrl-C ends nobody's work. If somebody has begun a session of that name meanwhile, you come into theirs and nothing is brought back.

It does not ask about what you have closed: when every shell of a session has ended by itself, with `exit` or Ctrl-D, its checkpoint goes within 30 seconds. It stays, and you are asked, when an agent sat there, when a signal has ended a program, when one ended with 255, as `ssh` does when its line breaks, and when the server ends before those 30 seconds are over. It asks only for the session that you start, only for the last server of this socket, and only when that server is proven to have ended: its process is gone, or this computer has started again since. In all other cases it asks nothing and names the command as before: when the number of the process is in use, when the layout was kept on another computer that shares your home folder, or when an older KOVAN kept it. Computers that were copied from one image and still have the same machine number look like one computer here: give each its own. In a pipe and with `--detach` nothing is asked. If a step fails, the name is free, the kept layout is as it was, and what was built until then stands in a session `recovered-NUMBER`.

### The same question for a program

A window of your own can ask instead of `kovan start`. This starts no server, removes nothing and looks at none of the folders:

```sh
kovan -L kovan kept --json
```

```json
{"format":1,"socket":"/tmp/tmux-1000/kovan","running":false,"without_closed":true,"sessions":[
  {"checkpoint":"auto-1a2b3c4d-1766000000-4242-main","name":"main","windows":3,"panes":7,"age_s":120,"last":true,
   "agents":[{"window":"0:api","folder":"/home/you/work/api","agent":"claude"}],"why":null}]}
```

It names every session that earlier servers of this socket had and that nobody has brought back, a session of the same name once, the latest. `last` is `true` for those of the last server. What a server that runs now (`running`) keeps itself is left out. `without_closed` says that sessions which a person has closed are not among them; a KOVAN without that key names them, too. `why` is `null` when the layout can be brought back; otherwise it is `running` (the number of that server is in use), `elsewhere` (kept on another computer), `unknown` (kept by an older KOVAN) or `unreadable`. `name` is `null` when only the shortened name of the file is left. It is given as it is, with any sign that tmux takes in a name, since the next command needs it so; clean it before you draw it. Windows and folders are cleaned. After a yes of the person:

```sh
kovan -L kovan recover-workspace auto-1a2b3c4d-1766000000-4242-main main --json
```

The layout gets its name when it stands, as with **Enter** above. The answer has one entry for each pane, with its `pin` as in `kovan snapshot`, its window and place in the layout, whether it stands above its own folder (`folder_gone`), and the line that gets its agent back. With `"done":false` somebody has a session of that name already: it stays theirs, and nothing is built. A failure is a message and an exit code other than 0, without an answer.

## Recover after losing a server

By hand, or under another name:

```sh
kovan -L kovan recover-workspace before-review recovered
kovan -L kovan -t recovered list
kovan -L kovan start recovered
```

Recovery first creates a detached session. Choose a new session name. Use the same account. A pane whose folder is gone, or one that you cannot enter, opens in the nearest folder above that is still there; so does one whose folder has a name that ends in `;` or holds a line break, a tab or another control character. Recovery names each of them and keeps the checkpoint. Put the folders back and recover under another name if you need them. A program that runs with other rights, for example a root shell, does not show its folder: KOVAN saves the one in which that pane began. Recovery opens a fresh shell in each pane, your own one, as `kovan start` does. If your shell's startup files change the folder, that holds here, too. If they end the shell, its pane closes: two seconds later recovery counts the panes, and with one missing it ends with an error and keeps the checkpoint. Reopen [agents](#get-an-agent-back) yourself. Running processes, unsaved editor content, model conversations and scrollback cannot be recovered from this file. Attaching a terminal with a different size can resize the layout. If recovery stops part way through, inspect the named session before trying another name.

### Get an agent back

KOVAN samples the folder and terminal modes of each agent pane separately. If it cannot detect an editing prompt (for example with dash), it keeps the checkpoint and returns `"whole":false` and `"line":null` even if the directory still matches.

Recovery starts no agent and types nothing. A startup script can look like a prompt and still change the folder. Wait for your shell to finish starting and verify the directory with `pwd`. **Type only the command and any ID shown in your own pane.** The words after the command explain the suggestion. Leave them out.

```text
Agents that sat here. None was started. To get one back, type its line in its pane:
  %3  0:api  /home/you/work/api
      claude --resume 0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9 the conversation that was open here
  %6  1:infra  /home/you/work/infra
      codex resume 01a2c8e2-a371-75a0-9b6c-143f5c6d7e8f the last conversation that was written in here
  %7  2:web  /home/you/work/web
      codex resume         check the folder, then choose from the list
```

When the saved Claude Code process, folder and nonempty conversation record match, KOVAN can suggest `claude --resume` followed by that conversation’s ID. It omits the ID for a window shared by two sessions, a duplicate ID, a conversation it detects as already open, or one whose record is no longer there. If you restore the layout twice before resuming, both copies can show the same ID. Resume it in just one pane.

For Codex it can suggest `codex resume` followed by the ID of the last conversation that was written in that pane. Codex keeps a conversation open that you left with `/new` or `/resume`, so KOVAN cannot tell which one was on the screen. When Codex runs with its service in the background, one process holds the conversations of all panes, and KOVAN suggests the list. Newer versions start that service by default; `daemon_auto_start = false` under `[features]` in Codex’s `config.toml` turns it off.

Without an ID, `claude --resume` and `codex resume` open the conversation list. A missing folder or an unconfirmed shell prompt leaves the pane without a suggested command. Resuming uses your current settings and permissions and may spend credits.

The names come from the small file beside the checkpoint. Without it, or when it belongs to another save, recovery works as before and names nobody. An older KOVAN ignores the file and leaves it lying when it removes a checkpoint; `kovan checkpoints --clean` of this version finds it.

The checkpoint format targets the bundled tmux 3.8a layout. Use at most 64 windows and 32 work panes per window with one optional leftmost sidebar. The file limit is 4 MiB. The current tests cover tiled panes. Floating panes and linked windows have no fidelity guarantee.

For an individual handoff, use `kovan restore ID %PANE` instead. See the [workspace test](../tests/workspace.sh) and [launch test](../tests/launch.sh) for the isolated acceptance scenarios.
