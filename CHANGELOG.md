# KOVAN changelog

## 0.9.0-alpha.26 · distribution candidate

- **`kovan update --check` only looks whether a newer signed release is offered.** It changes nothing, asks nothing and needs no terminal. When it cannot find out, it says why; that is no "up to date". With `--json` a program can ask. See [the command](docs/cli.md#update).
- **A module can say which of its operations want a plan.** `kovan modules --json` and the commands for its numbers show it in `access`: `allowed`, `plan_required` or `unknown`. KOVAN passes the word on and judges no plan. Linux only for now. See [the fields](docs/json-api.md#modules---json).
- **After your right to type was taken away, the four digits that KOVAN asks for and Enter give you the prompt back, also when tmux had stood still and went on meanwhile.** Until now KOVAN could pass over them there, and the prompt came only after about 30 seconds without a key. See [Take the right away again](docs/desk.md#take-the-right-away-again).
- **Scrolling up in Codex no longer makes an old question look like a new one.** Until now a resting agent could change to "needs you" on the way up and back on the way down, although nothing had happened. Until you are back at the bottom its state is **UNKNOWN**.
- When the program of a module has changed, KOVAN's message names its path.

## 0.9.0-alpha.25 · distribution candidate

- **An open terminal of a desk closes when its right to type is taken away.** Until now the owner's file was looked at only when the terminal was opened. Now KOVAN looks once a second. What runs there goes on. See [Take the right away again](docs/desk.md#take-the-right-away-again).
- **`kovan -S PATH desk --clients` says how many terminals are attached to a server now.** When it cannot know, it says so and gives no number. See [the command](docs/cli.md#desk---clients).
- **A view that closes because tmux does not answer says when your last input may not have arrived.**

## 0.9.0-alpha.24 · distribution candidate

- **[`kovan update`](docs/install.md#with-kovan-update) brings the next signed release into your installation** and asks before it changes anything. Servers, agents and open windows run on. `kovan update --back` goes back to the version before, without a network. It is new: it has been tried on Linux and on a Mac with Apple Silicon, with releases made for the trial, and no published release has come this way yet.
- **An empty Home names the agents that you can choose with N,** before you press the key: `claude`, `codex` or both, or that neither is on the `PATH`.
- **In Codex terminal views, KOVAN can pause before an Enter even when it arrives with a short stretch of typed text.** The pause adds up to 0.2 seconds; under load the whole way can take longer. A long line can still stay in Codex's box, and with the experimental `--fresh-input` also a line that had to wait for long. Check whether it was sent before you press Enter again. Tried with a stand-in for its model, on Linux with Codex 0.180.0 and on a Mac with Codex 0.179.0.

## 0.9.0-alpha.23 · distribution candidate

- **The one command installs the signed, ready program** and wants no build tools. That program runs on x86_64 Linux with glibc 2.39 or newer, as in Ubuntu 24.04, and on Macs with Apple Silicon. The command checks the installer of the release, and that one checks the signature, before anything is installed. It used to build KOVAN from its source; `--from-source` still does. See [Install](docs/install.md).
- **An installation that you stop with Ctrl-C says so.** The release's own installer said that the signature is wrong when it was stopped while it looked at it. It says `Stopped.` now, and the same line begins anew.
- [`kovan modules questions NAME --json`](docs/cli.md#modules) asks a module that offers it for three numbers about questions put to several names: how many still wait, how many have ended and are not marked, and how many answers came after the end. KOVAN receives the three numbers alone, and what is not known is `null`, never 0. Linux only for now.
- [`kovan modules turns NAME --json`](docs/cli.md#modules) asks a module that offers it which next step its open tasks wait for, and `kovan modules recent NAME --json` how many decisions there are and what the last 24 hours have brought. KOVAN receives the numbers alone, and what is not known is `null`, never 0. Linux only for now.
- With the experimental `--fresh-input` a Ctrl+C right behind a letter reaches an agent that writes without a pause. It was refused together with the letter.
- **An Enter in Codex now waits a moment behind letters that had to wait in KOVAN.** On a busy computer such letters reached Codex close together. It took them for a paste and the Enter right behind them for a new line. In the terminal views of the window the Enter keeps its distance now, 0.2 seconds at the most, and only behind such letters. Under load an Enter can still become a new line in place of sending. Look whether the line was sent before you press Enter again.

## 0.9.0-alpha.22 · distribution candidate

- **Back to the very conversation behind a restart.** When KOVAN brings a layout back, it names for each Claude Code the conversation that was open in that pane: `claude --resume NUMBER`, for you to type. For each Codex it names the last conversation that was written in there: `codex resume NUMBER`. Where that is not certain, or where Codex runs with its service in the background, the line opens the program's list as before. KOVAN still starts no agent and types nothing. See [Get an agent back](docs/workspace-recovery.md#get-an-agent-back).
- **A window's view of a terminal no longer ends by itself on a very busy computer.** tmux sometimes had no time left to say whether panes are synchronized, and KOVAN took the empty word for a yes. It asks again now.
- With the experimental `--fresh-input` fewer right keys are refused while an agent works and the computer is busy. A key that was typed before a question is refused as before.
- **How full the memory of a Claude Code is** stands beside its name in the sidebar: `82%` of the way to the next shortening, gold from 75 % and red from 90 %. KOVAN takes the limit from the conversation's own past and guesses none, so a new conversation shows the number of tokens alone. `snapshot` has it as `memory`. Not yet for Codex. See [How full the memory is](docs/terminal-guide.md#how-full-the-memory-is).
- **The one command says in plain words when it cannot fetch the source:** nothing was installed, and where the newest `install.sh` lies.
- **[Flow](docs/flow.md) says why a task waits:** no worker for the skill, all of them busy or paused, or an answer that is still to come. Beside it stands what an automatic wake would need. It is a preview: KOVAN wakes nobody by itself.
- **Flow's list keeps the title and the number of a task** in a window of 80 columns. The whole reason stands in the thread.
- **A long queue on another computer** comes page by page with `status --page N`, instead of an answer that says "delivery unconfirmed".

## 0.9.0-alpha.21 · distribution candidate

- **KOVAN opens in English on every system,** also on one that is set to Turkish. For Turkish type [`kovan language tr`](docs/cli.md#language); the choice stays. `kovan language system` follows your system as before, and `KOVAN_LANGUAGE` still goes before all of that. A session that runs keeps its language until `kovan start NAME`.
- **KOVAN's own code is under the MIT License** from this version on. Included code keeps its own terms; [NOTICE](NOTICE) names each part. Whoever has an earlier version keeps it under Apache 2.0.
- [`kovan modules add PATH`](docs/modules.md#manage-the-list) puts a module into your list, switched off. `on` shows what KOVAN will run and asks, `off` always works, `forget` takes the entry out and leaves the program and its records. A program that has changed is not started before you have looked at it. Linux only for now.
- [`kovan modules count NAME --json`](docs/cli.md#modules) asks a module that offers it how many messages wait, with `--as LABEL` for one name. KOVAN receives the number alone. A number that is not known is `null`, with the reason, and never 0. Linux only for now.
- When the last terminal is closed, the sidebar says how to open one: Ctrl-b c.
- [Installing on Ubuntu 24.04](docs/install.md#install-a-local-ubuntu-package) is four steps with lines to copy, and says what you see at the end.
- An [example module](examples/mesh-sundial/GUIDE.md) that you can build, check and add.

## 0.9.0-alpha.20 · distribution candidate

- [`kovan modules --json`](docs/cli.md#modules) says which modules you have added to your own list, and whether each of them answers. KOVAN brings none and starts none that does not stand in that list by its path and its SHA-256. Linux only for now. Whoever writes one finds what it has to answer in [Write a Hive-Z module](docs/modules.md).
- A Codex that you have scrolled up no longer reads as NEEDS YOU for that alone. It reads UNKNOWN until you are back at the end; while its title says that a turn goes on it reads WORKING, and with Action Required it reads NEEDS YOU.

## 0.9.0-alpha.19 · distribution candidate

0.9.0-alpha.18 was not published. What it had is in here.

- `kovan say` types nothing into a pane that shows another terminal, such as ssh, docker, sudo or tmux, also when the pane bears the label of an agent. It answers `gone`; the KOVAN over there writes to that agent.
- A program that you have given a grant for one server can ask for the list of just the sessions in that grant: [`operator-site-list`](docs/cli.md). Without a grant it gets the reason and no list.
- The desk of the machines says TURN FAILED too, for an agent on another computer whose last turn ended at an error. KOVAN over there has to know it as well: an older one is still shown as UNKNOWN.
- A program that keeps a KOVAN of its own beside yours can give it a place for its files, `KOVAN_STATE_HOME`, and a socket for its server, `KOVAN_SERVER_SOCKET`. The shells in it keep their own `XDG_STATE_HOME` and `TMUX_TMPDIR`. See [Settings](docs/settings.md#where-files-go).
- A [machine](docs/machines.md) with `ssh` can name the socket of its server over there, and not only the name of the server.
- `kovan say` writes also to an agent whose program has another name than its label, `node` or `python3` for example. It had answered `works` each time and typed nothing.
- `snapshot --views` names `say` among what this KOVAN can do for a window, so a window offers one message for several agents only where it can be sent.
- The packages carry the license texts of the Rust standard library too. It is in the program, and until now they did not name it.

## 0.9.0-alpha.17 · distribution candidate

0.9.0-alpha.16 was not published. What it had is in here.

- A program with a person before it can hand one text to one agent: [`kovan say`](docs/cli.md#say). It types nothing until the agent rests with an empty box, and presses Enter only when just that text stands there. It answers `sent`, `not_sent` with the reason, or `unknown` with what was typed, and it never tries twice. `kovan --help` does not list it yet.
- A line that you type while the connection stands still for a second no longer ends a [view of one pane](docs/cli.md#independent-keyboard-view). It stands at the next prompt, nothing of it runs by itself, and your next Enter runs it. The old bash of macOS (3.2) knows no paste markers and runs it at once. A paste right behind a command waits for the next prompt.
- A view whose window hangs ends when it is told to. It had stood there for as long as nobody read its terminal.
- KOVAN's own screens say NEW RESULT for UNREAD, and in Turkish YENİ SONUÇ for OKUNMADI and HAZIR for BEKLEMEDE. The names in the JSON have not changed.
- An agent whose last turn ended at an error reads TURN FAILED, no longer UNKNOWN. The desk of the machines still says UNKNOWN.
- A question that is higher than its pane reads as a question also while its heading is out of sight.
- `kovan snapshot` writes `~` for a home folder that has a second name too, `/tmp` on a Mac for example.
- An agent in a window knows the colours it is painted in: with `--look` a window tells its [view of one pane](docs/cli.md#independent-keyboard-view) the colour of its text and of its ground, and the bundled tmux answers a program that asks for them. Until now nobody answered, and an agent chose light or dark blindly. It works on a server that has begun with this version.
- A view that ends in the middle of a paste says that a part of it may have arrived, and to look first. It had said to paste again, and then the first lines stood there twice.
- A window can say why an agent stands small in it: with `--sizes` a [view of one pane](docs/cli.md#independent-keyboard-view) tells when its pane is smaller than its terminal, for example because a phone looks at the same agent, and when it fits again.
- Whoever starts Claude Code or Codex without having it reads where to get it, and not only that it is missing.

## 0.9.0-alpha.15 · distribution candidate

0.9.0-alpha.14 was not published. What it had is in here.

- A window can ask for running text that moves smoothly: with `--smooth` a [view of one pane](docs/cli.md#independent-keyboard-view) shows some thirty pictures in a second instead of twelve.
- Over a slow line such a view keeps its keys: with `--frame-ack` the window says which picture has arrived, and the next one goes out only then. On eight trial lines of 40 to 80 kB a second 320 of 320 keys came while the program wrote; a view of today brought 204.
- What you type into a view no longer waits for one picture after each letter when your terminal takes long to show what the program writes. This had come with 0.9.0-alpha.11.
- A Codex that somebody has scrolled up reads as working while its turn goes on. It had read as waiting for you.
- When an inserted symbol grows to two columns, the bundled tmux core keeps the text that follows it. A shell repainting the same symbol after backspacing also keeps the next letter.
- What is copied in a pane can reach the clipboard of the terminal that shows it. It is a new switch, off as it comes: [`kovan settings clipboard use`](docs/cli.md#settings), for servers that KOVAN begins after that. Read there what else it changes: also a terminal that you have attached by hand gets the copies of the panes in sight.
- With it a window can ask a [view of one pane](docs/cli.md#independent-keyboard-view) for the copies of that pane alone: `--copies`. A view never gives the text of another pane, and says so when it cannot tell whose it is.
- A [view of one pane](docs/cli.md#independent-keyboard-view) shows whole pictures: while a program says that it is in the middle of one (`ESC [ ? 2026 h`), the last whole picture stays, for 400 ms at the most from the moment that the view sees it.
- A view stays when the tmux server does not answer for some seconds, as on a computer under load. It had ended after three, with an agent in it that lived on. A key that is typed meanwhile is not sent, and the view ends.
- With `--frame-ack` the first changed picture behind a key goes out as soon as the one before has arrived, and no longer waits for its turn: on one computer some 7 ms and no longer 31.

## 0.9.0-alpha.13 · distribution candidate

### Highlights

- **A window can begin a shell on the other computer.** Whoever sits before an agent of another computer and wants a shell beside it had to log in there by hand. With `start = true` in the entry of that computer a window may ask KOVAN there for one: it stands in the folder of the agent, on the same tmux server, and a line that breaks in the middle leaves one shell and never two. `kovan` itself has no key for it yet. The entry guards against a mistake and is no wall: who can log in there can begin anything there. An older KOVAN refuses a file with `start` in it. [A shell on the other computer](docs/machines.md#a-shell-on-the-other-computer)
- **A name can come through the input.** `kovan name PIN --input BYTES` reads the text from standard input, for a program that names a pane on another computer: the name stands in no list of processes there, no shell on the way reads it, and a connection that breaks in the middle gives no half a name. `own_view` says `name-input` where it is known. [Name](docs/cli.md#name)
- **One list in the interactive desk.** The right side shows only the chosen pane. Press **F9** then **w** for its whole window or to switch back. [Desk](docs/desk.md#why-are-there-two-lists)
- After many restarts, `kovan start` shows up to eight recovery commands and tells you how to list saved sessions. The retention policy is unchanged.
- When you move the last window to another session, KOVAN keeps the old checkpoint until the new save covers the same panes and their recovery details.
- If the sidebar hook cannot be renewed, `kovan start` warns you and resumes the session. On macOS, `open --all` checks the running executable before updating a sidebar.
- [`kovan snapshot`](docs/json-api.md#snapshot) shows a recent background task count from Claude Code’s `Stop` hook. If the count is unknown, the field is absent.
- The [machine desk](docs/machines.md) shows when it last heard from each SSH host with panes, even in a narrow list.
- **Check the remote pane before typing again.** When the SSH view ends or its machine goes offline, the desk warns that keys may still arrive or may be lost. [Machine desk](docs/machines.md)
- The [roadmap](docs/ROADMAP.md) and [backlog](docs/BACKLOG.md) now link the seven user reports to their fixes and show which trials remain open.
- The tests now ask KOVAN to write checkpoints, reports, hooks, machine records and worktree marks.

### Agent detection and questions

- A Codex goal with a wrapped follow-up still queued no longer appears done.
- Typing “Back to bottom” on a line of a Codex draft no longer makes the pane appear scrolled.
- An idle Codex pane stays recognizable in projects named `interrupt-controller` or `queued-jobs`.
- On Linux a running child with a truncated multibyte name no longer makes its shell appear alone.
- Process checks now recognize OpenCode, Gemini and Qwen alongside Claude and Codex.
- KOVAN recognizes Claude Code started from a shell by its versioned executable.
- Numbered steps in the last answer stay in its text so the original choices remain visible.
- Wide characters in a wrapped answer no longer turn its continuation into an extra choice.
- A pane moved to another session no longer lends its question to the old session.
- A question that replaces another during a screen read no longer inherits its waiting time.
- A command awaiting approval keeps repeated spaces inside quoted filenames.
- The desk shows the whole permission question when it wraps onto another line.

### Sessions and sidebar identity

- A program that replaces a sidebar appears in `list` and you can open a new sidebar beside it.
- `next` leaves focus alone if another program replaces the selected agent during the scan.
- Reopening the demo keeps a renamed example without starting another copy.
- `open` remembers the only session it found. If that session ends while it waits, it leaves the replacement alone.
- A sidebar keeps the width you dragged it to after a refresh or a height change, even without a width setting.
- When a large screen crosses the size limit in the middle of a letter, `classify` reports the size limit.

### Remote machines

- Listing machines no longer hangs when an endpoint exits and another process holds its pipes open. A completed reply still counts.
- A missing picture reply no longer looks like synchronized panes.
- An empty operator grant now says that no sessions are configured.
- A single key can reclaim the pane size even when another view resized it between frames.
- The machine desk follows the size of the window selected by a second client in the same SSH session.
- A machine join refuses to open a different program that took the selected pane while it was connecting.

### Flow

- Flow waits for the clock to catch up before adding an alert that would predate the last event.
- Sending the same Flow result again works after a clock correction and keeps one copy of the result.
- Flow shows usage for malformed task commands even when the task does not exist.
- `flow read` now refuses an empty recipient, so it cannot mark an unaddressed event as read.
- Flow suggests retrying a claim or release only when tmux fails to answer the pane check. A restarted server reusing the same process ID no longer triggers that advice.
- The Turkish Flow desk now shows event names in Turkish and preserves the original messages.

### Snapshots, search and waiting

- `snapshot --names` leaves out the name of the program when another one comes to the front while it reads. The pane stays in the answer.
- `wait --until working` can confirm a busy agent while it is still printing.
- `snapshot --follow` answers a final `now` request when its input closes. Closing still cancels a pending `wait`.
- Refreshing `find` keeps the match you were reading even when newer results arrive first.
- `find` takes just the first nonempty line of a paste even when lines end with a carriage return.
- A lowercase Greek search in `find` also finds words ending in capital sigma.

### Hooks and task history

- On Linux a long name cut inside a wide character no longer stops hook updates.
- Hook settings now work when the path to KOVAN contains an apostrophe.
- Task replay no longer blames a change for a check that never ran.
- A denied tool no longer looks like it is still running when its call number is known.
- A child that stops before its parent reports a state no longer leaves its approval open in the timeline.
- Finishing an MCP command in a different folder no longer clears the pending approval.

### Home and sidebar

- A restarted server no longer inherits stale panes from the last server on the same socket.
- The desk no longer labels the previous pane as active when the client fails to answer.
- Home keeps the launch error visible until your next key or click, even with a search filter applied.
- Choosing a group with the same name as its session now shows only the panes in that group.
- Home shows a dash when it knows only a pane’s nickname and cannot name its process.
- Home waits for a fresh Enter before opening a stale search result. A second Enter already in the input queue cannot confirm it.
- Fit stops reducing the font if a window resize leaves fewer rows and columns.
- In the desk, +, - and = dismiss the agent picker or help. Enter then acts on the selected pane.
- You can search the desk for a state as it appears on screen, including translated and short labels.
- The desk keeps unreachable machines in the list without counting them as panes.
- The desk drops a delayed question after the agent resumes work, even if the same agent asks again.
- A late sidebar refresh no longer changes which pane Enter opens after you move the cursor.

### Launch and worktrees

- Renaming a branch while a removal is pending now requires a new confirmation.
- When only another user can run the first program in PATH, launch checks the next folder.
- The launch preview warns when it cannot resolve the folder of a running agent.
- An ignored file named with a leading ./ now matches the same file without it.
- A moved worktree with a stale registration now appears under missing repositories in the full list.
- Cleaning up an ended launch now leaves a replacement running in the same pane alone.

### Reviews and boards

- If two reviews arrive while KOVAN reads comments, a later inline comment no longer causes the earlier verdict to be skipped.
- The comments cursor can now reach discussion entries beyond the first thousand and stops at the last one.
- A slow comment check that spends the remaining wait no longer starts another poll.
- Jumping to the end of a difference no longer counts skipped lines as seen.
- An inline comment published between two GitHub reads no longer appears twice.
- An empty board keeps the column you chose when the list refreshes.
- Before opening a pull request KOVAN now checks that the base as well as the head still matches the comparison you saw.

### Handoffs and settings

- The inbox now uses the same instant for the age and expiry of a handoff.
- The inbox checks again before calling a handoff orphaned when its session appeared during the scan.
- `inbox --all` shows orphaned handoffs even when a new tmux server has reused the old process ID.
- KOVAN skips programs you cannot execute and keeps looking in the remaining folders on PATH.
- A handoff that lost its reservation to a newer one stays expired even if the clock or expiry setting changes.
- An edit that would make the settings file too large now leaves the original settings intact.

### iTerm2

- If the iTerm2 gateway closes during a notification batch, items not sent are eligible on the next poll.
- One failed iTerm2 profile update no longer leaves earlier tabs with outdated badges.
- A replacement tmux server can announce its first approval even when it reuses an old pane number.
- An old iTerm2 pane button asks you to refresh after the server restarts instead of focusing a reused pane number.
- A local iTerm2 desk managed by an activity feed is now labelled monitor in the dry run.
- The iTerm2 Desk refreshes access labels when a machine changes to monitor-only.

### Recovery

- If tmux fails to clear a save warning, the sidebar retries on the next save.
- When a window has only its sidebar left, saves still include work in the other windows.
- `kovan checkpoints` counts files that appear to predate their server after a clock adjustment. Cleanup still leaves them alone.
- If a shell changes folders during recovery, KOVAN keeps the checkpoint and withholds the agent's resume command until the saved folder can be confirmed.
- A saved layout uses the agent identified in the pane even when an older label names another agent.
- Recovery offers a conversation picker even for a single agent. Check the folder after shell startup, then choose the conversation yourself.

### Terminal input and scrolling

- Mouse clicks in wide terminals no longer type a spare digit in the pane.
- A late answer no longer types its digit into the pane when the end of the answer is delayed a second time.
- A completed marked paste at exit no longer asks for confirmation of earlier typing.
- Scrolling up in a short terminal starts from the visible rows without skipping a line on the first key or wheel turn.
- A cursor awaiting a line wrap stays on the last pane cell in a wider terminal.
- When a key returns you from history, KOVAN discards an Enter in the same typing batch so a hidden prompt cannot accept a shortened answer from that batch. Check the prompt before typing again.

## 0.9.0-alpha.12 · distribution candidate

- **Refresh sidebars after an update.** `kovan open --all` replaces old sidebars in place and opens missing ones unless the session has switched that off. It leaves working panes, unrecognized programs and sidebars with keyboard focus alone. [Install](docs/install.md)
- **The sidebar goes along with its window.** A window that was moved to another session kept a sidebar that listed nothing. It lists the agents of the session where it is now, also when the first one has ended. [Sidebar](docs/wiki/sidebar.md)
- **The sidebar has the width that you want.** A session can have a `@kovan-sidebar-width`, and KOVAN no longer takes 30 columns back to 26. [Settings](docs/settings.md#pane-options)
- **A session from before an update gets its sidebars as well.** `kovan start NAME` renews what opens one in each new window. It leaves personal and inherited hooks alone, even if you change one during startup.
- **A name that you gave to a shell stands everywhere.** The desk and Home showed the name of its window. [Label a pane](docs/desk.md#label-a-pane)
- **The guides say which tmux talks to KOVAN.** On Ubuntu 24.04 a plain `tmux` inside a session of KOVAN said "server exited unexpectedly", though nothing had ended. [Troubleshooting](docs/troubleshooting.md)
- **The Home of iTerm2 opens the agent that it shows.** After a search, and in some orders of the list, the open key led to another one than the preview.
- The [desk guide](docs/desk.md#why-are-there-two-lists) explains which list gets your keys and how to turn off a session’s sidebar. The Turkish CLI and JSON guides are up to date.
- The page on [worktrees](docs/worktrees.md) is there in Turkish, too. The tests end in a Turkish locale as well.
- The installation guide links to the source revision that the installer checks before building.
- **A snapshot says to which team a pane belongs.** The grant of an operator gives names to groups of windows, and only KOVAN's own desk showed them. `kovan snapshot --names --operator` has a `"team"` for each of these panes now, in the order of the grant. [Snapshot](docs/json-api.md#snapshot)
- **A report does not speak for the input box.** `kovan report claude idle` said for 30 seconds that the agent rests, also with half a line of a person in its box, and `kovan wait --until idle` ended there. A script that waits and then sends would have sent that line with its own. With a line in the box, or while the screen cannot be read, a report of `idle` or `done` does not count now: the state is `unknown`, as without a report.
- **Call an agent what you like.** Six agents in one folder had one name in the list. `kovan name PIN "payment page"` gives one pane a name of its own, and `kovan name PIN --clear` takes it away. The sidebar, the desk, `kovan list` and `kovan snapshot --names` show it, and the agent hears nothing of it. [Name](docs/cli.md#name)
- **An agent in Python has its name.** One that is a script with its Python in the first line, as pip and uv install it, stood in the list as `python3` and without a state when it was typed at a prompt. KOVAN looks at the name of the script now, on Linux. It is not tried on macOS; where the name is missing, `@kovan-agent` still says it. [Sidebar](docs/wiki/sidebar.md#names)
- **An agent with half a line in its box rests, and KOVAN says so.** Whoever had begun to type and not sent it read **UNKNOWN** there. Now it is **STANDBY ✎**, for Claude Code and Codex, when nothing but that line speaks against rest. For programs `state` stays `unknown`, beside a new `"draft": true`: whoever sends into such a box would send the line as well. [States](docs/desk.md#states)
- **A reader can say whether a shell stands at its prompt.** `kovan snapshot` has a new `"prompt": true` for a shell whose line editor reads. A question of the shell itself, such as `read -p` or the one of zsh before `rm *`, is none, so that a program can tell a letter for a line from an answer. [Snapshot](docs/json-api.md#snapshot)
- **A new shell has one row.** KOVAN's own sidebar stood beside it in `kovan list` and `kovan snapshot` until it had its mark, for a few hundredths of a second, and a window that reads just then showed it as a program that had ended. It is known by its command now.
- **A window around a view can show how far back you look.** With `--past` the view says how many lines lie below and how many there can be, and goes to the line that a scroll bar names. Nothing of it reaches the program in the pane. [Own view](docs/cli.md#independent-keyboard-view)
- **A view can pass on the address behind words.** Programs can print "the report" with a web address behind it, and a view dropped the address without a word. With `--links` a window around the view gets it and can show it to you before it opens anything. Only whole addresses of `http` and `https` come through. [Independent keyboard view](docs/cli.md#independent-keyboard-view)
- **A slow line makes no Escape out of an arrow.** A line that parted an arrow, or a word of the window around a view, right behind its first byte left a lone Escape there, and the agent broke off its turn. A window that sends `--escape` says which one is a key. [Own view](docs/cli.md#independent-keyboard-view)
- **A bell is not lost any more.** `make; printf '\a'` in a shell that nobody looks at rang for nobody. The server that KOVAN begins counts the bells of each window now, and `kovan snapshot` says the number, so that a program can show where it has rung. It changes nothing on a server of yours. [Snapshot](docs/json-api.md#snapshot)
- **A program that ends at once is told as ended.** `kovan launch --wait` said now and then, some two times in a thousand, that the target "was replaced or moved" when the program had ended in that very moment, and its `--json` was empty.

## 0.9.0-alpha.11 · distribution candidate

- **An agent beside others in one tmux window opens in a view of its own.** Whoever has split a tmux window for two agents got a view of neither. With [`machine-join … --beside`](docs/cli.md#independent-keyboard-view) each of them has one: it shows and types into its own pane alone, whatever happens beside it, and changes no size there. `kovan find` reads such a pane as well.
- **A script of your own with the name of an agent stays one agent.** When a shell script called `claude` or `codex` ran a command in `$(…)`, KOVAN took that moment for another agent: the pane was missing in the list for one reading, and an open view of it could end.
- **The desk says what an agent asks.** Select an agent that needs you, and its question stands below the list: the command that it wants to run, or what it wants to know. You need not open its terminal to find out. KOVAN reads it at that moment, of this one agent, and keeps it nowhere; on another computer it wants a KOVAN that knows `kovan question`. When the words cannot be read, the row says that something is asked, and that is all that a `--monitor` on the wall ever says. [The desk](docs/desk.md#what-an-agent-asks)
- **The desk says where Enter and F10 lead.** With another agent selected than the one that the terminal shows, the row below names both: **Enter** opens the selected one, **F10** goes back to the one that is shown.
- **The sum below the desk's list counts who needs you, and nobody else.** An agent that waits for its own helpers stood there under "need help".
- **The list of the desk gets its width back.** Behind a window that was narrower than 60 columns for a while it took more room than before.
- **Look back further.** On a server that KOVAN begins, a pane keeps 10,000 rows of what went up, as other terminals do; tmux's own number is 2,000. An agent that fills them all takes some 6 MB. Your own tmux servers keep your number, and one of KOVAN that runs already keeps its own until it is begun anew.
- **Shift+Home, Shift+End, and Ctrl+Shift with the arrows look back as well.** In a view that shows one agent alone they lead to the first line, to the present, and by one line up or down, as in other terminals. They had gone to the shell, which wrote their letters into its line. An editor on the other screen still gets them. [View](docs/cli.md#independent-keyboard-view)
- **What you type before the other computer is there arrives as you typed it.** In the machine desk an agent that is chosen begins with a login. Enter came as a line end when it was pressed before that stood, so an agent took it for a new line. Backspace and the other keys of a line stay as they are, too. [Machines](docs/machines.md)
- **The check-up says when the desk can keep no connection.** Without a private folder for its socket, as in a cron job, each reading of another computer makes a login of its own, and nothing on the screen said why it is slow. [Doctor](docs/cli.md#doctor-and-check-up)
- **A reader can say where a shell stands.** `kovan snapshot --names` has the last part of the folder of each pane and the name of the program in front, so that six shells need not have one name in a window. The way to the folder and the words of the program are never in it. [Snapshot](docs/json-api.md#snapshot)
- **A page ends with its terminal, also when nobody tells it.** Begun under `nohup`, or by a service that ignores the hang-up signal, Home, the desk, the board, the settings and the review stayed when their terminal went, and each took a whole processor. They end now, on Linux and macOS
- **A key that you hold down shows while you hold it.** In a view that shows one agent alone, KOVAN put its look off for as long as the next key lay there, 400 ms at most: whoever deleted a long word saw nothing, and then all of it at once. It looks every 40 ms now, and where a look takes long, as over a slow line, the looks have a quarter of the time and the keys the rest.
- **A question that the server answers does not wait for the disk.** Before each one, some for each key, KOVAN looked whether its tmux program lay there. It looks for it now when it has to start it.
- **A digit answers the question that you have read, or none.** A window around a view can give an agent the digit for one question (`--answer`). It goes only when that very question still stands there and the agent has written nothing since. [Own view](docs/cli.md#independent-keyboard-view)
- **A folder that has gone sends nobody to another server.** When `TMUX_TMPDIR` named a folder that was not there, or was empty, tmux took `/tmp` without a word. A script whose own folder had been cleared away then listed the sessions of every day, or ended them. KOVAN asks nobody in that case and says what to do. [Where files go](docs/settings.md#where-files-go)
- **A shell that you have left is gone.** After `exit` in the last shell of a session its sidebar stayed there alone, in no list and at work for as long as the server ran: twenty of them took about a third of a processor core on the computer where we measured. It ends by itself now, one to two minutes after the last look at it. [Sidebar](docs/wiki/sidebar.md)
- **What you have closed is no crash.** KOVAN kept the layout of a session also when you had left its last shell with `exit`, and asked about it after the next crash. That layout goes now. It stays where an agent sat, where a signal has ended a program, and where an `ssh` has lost its line. `kovan kept --json` says so with `without_closed`. [After a crash](docs/workspace-recovery.md#after-a-crash)
- **A Codex that asks because of its limit is seen.** Codex 0.179 puts a question in the place of its composer when a usage limit is reached or comes near, and when a plan is ready. KOVAN took it for a draft and said UNKNOWN. It says that the agent waits for you now, and `kovan question` has the words and the choices. So does a Codex whose tool waits until you have signed in or opened a link, and one that has lost its server. A menu that you open yourself is no question. [Its kinds](docs/json-api.md#question)
- **A new Codex is IDLE before its first task.** It has no row with its model yet, and KOVAN waited for one.
- **A reader that stays tells a changed state at once.** A `wait` of `kovan snapshot --follow` is answered as soon as a state has changed: when one of thirty agents asked a question, the answer was there after about 0.1 s (95 of 100, on one Linux computer; with a hundred agents 0.3 s). While nothing prints, the reader sleeps and tmux is asked twice a second. [Snapshot](docs/json-api.md#snapshot)
- **A server that stands still holds nobody up.** When a question goes to tmux by its program, the server gets the output of that program in its hands, too, and KOVAN waited until the server had let go of it, however long that took. It waits for as long as for any answer now, and says then that tmux did not answer.
- **"Timed out" does not say that nothing happened.** When `kovan launch`, `start`, `task` or another command that makes something gives up on a server that stands still, it says that it may have happened all the same, and to look at `kovan list` before you try again. [Troubleshooting](docs/troubleshooting.md#session-and-target-errors)
- **An agent in a worktree of its own.** `kovan launch AGENT DIR TASK --worktree` makes a git worktree with a branch of its own and starts the agent there, so that two agents no longer write into the same files. It is off until you turn it on with `kovan settings worktrees use`. `kovan worktrees` shows them. `kovan worktrees remove NAME` takes one away, reads every file first, and leaves it alone with the reason when something would be lost. The branch always stays. With `kovan settings links use` and `--link node_modules` a heavy folder of yours stands in it as a link; the link goes with the worktree, the folder stays. [Worktrees](docs/worktrees.md)
- **A search in what lies above the screen.** An agent has worked for an hour, and you want to know where that error was. `kovan find PIN` shows everything that the pane has written: type a word, and Enter goes from match to match. It is a program of its own that sends no key, so nothing you look for can reach the agent. [Search](docs/wiki/find.md)
- **A long line is copied whole.** In a view that shows one agent alone, a command or a web address over several rows fell into pieces when you copied it: each row ended with a line end of its own. Your terminal knows now that the rows are one line, also in what lies above the screen, as long as it is as wide as the pane.
- **A desk clears up behind the ones before it.** Each `kovan desk` has a small tmux server of its own, and the socket of that server stayed in `/tmp/tmux-UID` for good. A new desk takes away the dead ones of desks that have gone. It touches no other name and no socket that answers.
- **The desk keeps its connection to another computer.** It made a login for every reading, some 25 in a minute, and one more for each terminal that you opened. It makes one now, and a new one every ten minutes. It ends with the desk. `keep = false` in the file of the machines turns it off, and for a key that wants a touch it is off until you say `keep = true`. [Machines](docs/machines.md#one-connection-that-the-desk-keeps)
- **A view stays when a sidebar opens beside it.** KOVAN makes its sidebar and marks it a moment later, and on a busy computer a view of that window had ended by then. It waits for the mark for up to a second now, and no key passes meanwhile.
- **The tmux of the Mac package is the same at each build,** and a release stops when it names a folder of the build.

## 0.9.0-alpha.10 · distribution candidate

- **NOTICE says which of Herdr's rule files KOVAN has changed.** It said that all 22 are unchanged, and three are not: those for Claude Code, Antigravity and Kiro. The sentence was wrong since 18 December. Each of the three says it in its first line now, and a check compares all 22 with Herdr's own.
- **After a crash you wait for your shells and not for the clock.** KOVAN waited two seconds to see whether each shell stays open, before it let go of the checkpoint. It sees now when the shells have reached their prompts, and goes on 0.2 seconds later: 12 windows with 30 panes stood after 0.5 seconds instead of 2.3, on one computer with bash; zsh and fish are seen in the same way. A shell that does not edit its line, such as dash, still gets the two seconds, and so does a startup file that asks for a key.
- **You can delete the folder in which you began KOVAN.** Its server stands in `/` for as long as it runs, so new windows, shells and a recovered layout open where they should. [A window opens in the wrong folder](docs/troubleshooting.md#session-and-target-errors)
- **The desk takes the folder of a pane by its whole name.** **N** starts an agent in that very folder, also when its name ends in a blank.
- **A recovery says of each shell that does not stand in its own folder.** The folder can be gone, closed to you, or have a name that ends in `;` or holds a line break; the line names it and the one that was taken, and `--json` has `folder_gone`. [Recovery](docs/workspace-recovery.md#recover-after-losing-a-server)
- **An agent needs no first task, and its session gets the name that you give.** `kovan launch claude "$PWD" --session shop` opens Claude Code in the session `shop`, and it waits for you. Without a name it is `task-` with a number, as before. The agent gets the PATH of the terminal in which you type, also when the server was begun elsewhere. When it ends at once, `--wait` takes its own pane away and no other window of that session. `--json --started` names the pane as soon as it is there, for a program that shows the terminal while the agent comes up. [Launch](docs/wiki/launch.md)
- **A key takes a quarter of the time.** In a view that shows one agent alone, each key started four tmux clients, and to start a program takes longer than the answer: 16 ms from the key to its letter on the computer where we measured, and 4 now. KOVAN asks the server by itself now. The rules for a key are the same, and one that may have gone out is never sent again. `KOVAN_ASK_BY_PROGRAM=1` brings the old way back. [How KOVAN asks tmux](docs/architecture.md)
- **A reader that stays.** `kovan snapshot --follow` answers one line with one object, for a program that shows states all day long. [Snapshot](docs/json-api.md#snapshot)
- **`kovan review` names new files.** An agent had made ten files, and the page said "No changes.", because Git did not know them yet. Their names stand above the changes now, 200 at most, and never what is in them. [Review](docs/cli.md#review)
- **A crash in the middle of a save loses no layout.** KOVAN wrote the layout first and then whose it was. When the server or the computer ended between the two, nobody could say any more whether that layout may come back, and `kovan start` did not ask. It is the other way round now, and the layout before it keeps its own words until the new one stands.

## 0.9.0-alpha.9 · distribution candidate

- **An agent begins in the folder that you name, or not at all.** Whatever the name of that folder is, and also when the folder goes in the moment of the start: then `--wait` answers `ended`. A folder that you cannot enter is refused before anything starts, and a recovered shell opens in the nearest one above and says so. [Launch](docs/workspace-recovery.md#preview-a-task)
- **The list does not wait for the disk.** Every half minute the sidebar saves the layout, and while it did so its list stood still, for seconds on a busy disk. The save goes on beside the list now, and a new sidebar shows its agents before the first save is done. [Automatic checkpoint](docs/workspace-recovery.md#automatic-checkpoint)
- **The same source gives the same tmux.** Which of two files a checkout had written last decided whether the parser of tmux was made anew. The one that is shipped is taken, always.
- **One oldest macOS for the whole Mac release.** `kovan` was built for macOS 11 and the tmux beside it for macOS 26, the one of the computer that built it. Both are built for macOS 14 now, with libevent from its own source, and a release stops when a part of it needs more. Tried on macOS 26 only.
- **Helpers are work, a shell is not.** A Claude Code agent with "2 background agents" in its last line waits for them, and KOVAN says WAITING. So it does with the hooks installed, also when a shell runs beside the helpers. With a shell or a task alone it says BACKGROUND, as before.
- **One letter means one thing.** In the rail of the desk **n** started an agent, while it shows who needs you in Home and in the sidebar. It does that in the rail, too, and the large **N** starts an agent on every screen. [Desk rail](docs/keyboard.md#desk-rail)
- **A new window has its sidebar.** **Ctrl-b c** opened a bare window, and one had to type `kovan open` in it. A session that `kovan start` or `kovan launch` makes does that by itself now; the keys stay in the new shell. `@kovan-window-sidebar off` ends it. [Settings](docs/settings.md)
- **A busy computer gets more time.** `kovan start`, `launch`, `task` and the others that make something gave up after three seconds with "tmux client timed out". They wait ten, and so do `list` and `inbox` for a person at a terminal. Views, and programs that ask, hear after three as before.
- **A place for your settings.** `kovan settings` shows two switches, `worktrees` and `links`, what counts for each and who decides it. Both start at `forbidden`. You change them at a terminal, the owner of a computer can lock them for everybody, and nothing in a repository can turn them on. This version makes neither worktrees nor links: the switches come first. [Settings](docs/cli.md#settings)
- **The settings have a screen.** **,** in Home opens it, in English and Turkish. It shows who decides about each switch. To forbid takes one key, to allow takes a yes. [Its keys](docs/keyboard.md#settings)
- **A program can ask what was kept.** `kovan kept --json` names the sessions of the last server with their agents, and starts no server; `recover-workspace NAME SESSION --json` brings one back and names each pane by its pin. [For a program](docs/workspace-recovery.md#the-same-question-for-a-program)
- **A second crash right after a recovery loses nothing.** The layout that came back was kept under a passing name for up to 30 seconds, so `kovan start` did not ask about it when the server ended again. It is kept under its own name at once now, and the older checkpoint goes only after that.

## 0.9.0-alpha.8 · distribution candidate

- **The settings of ssh come from outside the repository, too.** `KOVAN_SSH_CONFIG` names a file outside, and `SSH_ASKPASS` a program outside. A link in the repository counts as inside, wherever it leads. [Where programs come from](SECURITY.md#where-programs-come-from)
- **The iTerm2 front end takes the same ssh.** It asks KOVAN which one that is, so the rule stands in one place. A kovan that it finds by PATH lies outside of the present folder as well; the one recorded at the installation still comes first.
- **`kovan review` shows a submodule by the commit that is recorded for it**, and starts no git in there. For the changes inside, run it in the submodule. It lets git fetch nothing: when an object is missing, it says so.
- **A resting Codex in a narrow pane is idle.** When it has warnings of its own to show, Codex leaves out the hint for its shortcuts there, for example in a window of 80 columns beside the sidebar. KOVAN read such a pane as unknown, so nothing was said when Codex had finished.
- **A wrong command says what was wrong.** `kovan lunch` answered with 58 lines of help, and the word that was wrong was not among them. Now KOVAN names it, asks whether you meant `launch`, and shows only the lines of a command that was written wrongly.
- **The keys of the desk.** `?` in the rail shows the keys that work there. Among them is one that stood nowhere: **n** starts an agent beside the selected pane. [Desk rail](docs/keyboard.md#desk-rail)
- **The way into the sidebar stands on the screen.** The last line of a session names `Ctrl-b ←`. A session that runs already gets the line with the next `kovan start NAME`.
- **One word for one thing.** A plain shell is SHELL on the task board, too, where it read UNKNOWN, and one pane is no longer "1 panes".
- **Start an agent from the first screen.** `kovan` offered a shell, SSH and a demo, and no agent. **N** asks which agent, in which folder and with which task, and then shows the preview that `kovan launch` has. Nothing starts before Enter there. [Home](docs/keyboard.md#home)
- **A launched agent sits in KOVAN, too.** The session that `kovan launch` and **N** make had the bare green row of tmux. It has the last row and the colours of `kovan start`.
- **iTerm2: a click on a pane works, and so do the notifications.** The panels that start with iTerm2 did not know the window that `kovan-iterm2 start` opens. They find every session of their server now. [iTerm2](docs/iterm2.md)
- **iTerm2: one thing no longer silences the rest.** A failed turn, a draft in a composer or a half-made handoff ended all notifications, and what waited before a window was attached was never announced. A draft is not announced: it is your own typing.
- **iTerm2: no page is a dead end.** Inbox, Flow and Desk have **Refresh**, a page that could not be loaded has a way on, and the panels come back when `kovan-iterm2 desk` ends. `kovan-iterm2 open` a second time shows the workspace.
- **iTerm2: `kovan-iterm2 --kovan PATH doctor` looks at that KOVAN**, and an option that a command cannot use is refused. A KOVAN that is slow gives a sentence and no traceback.

## 0.9.0-alpha.7 · distribution candidate

- **A new agent begins with a session of its own.** Claude Code and Codex give names of their session to the programs that they start. KOVAN takes these out of its own environment, and out of a tmux server right before it opens a pane there. Your settings stay. `kovan doctor` says a name of that kind that it does not know yet. [What is taken away](SECURITY.md#the-session-of-an-agent)
- **A map of KOVAN.** Sixteen ideas in English and Turkish, one short page each, joined with their commands, settings, source files and tests. `make check-docs` holds it against the program. A [page of all settings](docs/settings.md), and `llms.txt` for agents that read. [The map](docs/wiki/README.md)
- **A dialog that KOVAN does not know is never idle.** Claude Code 2.1.356 asks by itself how full a talk may get, and its last row says "esc to close". KOVAN went by the title of the window, which stays that of an agent at rest: somebody was asked and nobody was told. Such a question reads NEEDS YOU now, whatever it calls its Esc key, and `kovan question` prints it. For Claude Code, as for Codex before, a title alone no longer means idle: without an empty prompt on the screen the state is unknown.
- **`kovan launch` from a pane.** An agent or a script that sits in tmux itself got the whole help for an answer, although `--yes --wait` is made for it. It starts now, and without the two you read in one sentence what is missing.
- **After a crash, one command.** `kovan start` offers the layout that was kept, and Enter brings it back under its own name. Before, it opened an empty session and named the kept layout when you left. [After a crash](docs/workspace-recovery.md#after-a-crash)
- **`kovan review` takes git and gh from outside the repository.** Programs of these names that lie inside the repository at which you look are passed over, and KOVAN says so when there is no other.
- **ssh comes from there, too**, for every machine and for `kovan remote`, and so do python3 of `kovan browse` and mesh-list.

## 0.9.0-alpha.6 · distribution candidate

- **Who sat where, after a crash.** `recover-workspace` names each pane where Claude Code or Codex ran, with the line that gets the last conversation of that folder back. It starts nothing and types nothing. [The offer](docs/workspace-recovery.md#get-an-agent-back)
- **A layout that is not saved says so.** When the automatic checkpoint fails (a full disk, more than 64 windows), the last row of the sidebar reads **Not saved**, and `kovan -L SERVER checkpoints` names the reason for each session. Before, it was silent.
- **Your own shell after a recovery.** `recover-workspace` opened `/bin/sh` in every pane. It opens your shell now, as `kovan start` does.
- **Which grant file is missing.** Whoever installed KOVAN beside another copy read "endpoint unavailable or request refused", because `machine-operator.toml` had stayed with the older one. The installer now names the files that stay behind, and `kovan snapshot --operator`, `kovan desk --operator` and the list of `kovan machines` name the one that is missing. A view that is opened from another computer hears no more than before. [Desk messages](docs/troubleshooting.md#the-desk-does-not-start)
- **A busy computer no longer ends your view.** tmux gives an answer 100 ms, leaves the rest of it empty and says nothing. On a computer under a heavy load KOVAN took that for a pane that had gone, or ended a view with "unexpected answer about the pane", also in the middle of a paste. A mark at the end of each answer shows now whether it is whole, and a cut one is read again. When none is whole, KOVAN says so and does not guess. Only questions are repeated, never anything that types or opens. `kovan wait` and `kovan preview` no longer say on such a computer that a pane is not there while it is.
- **Open a pull request from what you have read.** `kovan review --open` shows GitHub's own difference and opens the request after a typed `yes`. [How it asks](docs/cli.md#open-a-pull-request)
- **Comments reach the agent that opened the request.** The agent runs `kovan review --pr N --comments --wait` in the background. That ends when somebody who may write there has written something, and nothing is typed into its pane. [Comments](docs/cli.md#comments-for-the-agent-that-opened-it)
- **Has it begun?** `kovan launch AGENT DIR TASK --wait` says whether the new agent has begun, needs you or has ended, with an exit code for each. `--yes` starts it from a script and stops when another agent works in the folder. [The five answers](docs/workspace-recovery.md#know-whether-the-agent-has-begun)
- **`kovan review` speaks Turkish, too.** Its screen, its page of keys and everything around the question of `--open`. What goes into a file or to another program stays as it was.
- **The first screen speaks Turkish, too.** With `KOVAN_LANGUAGE=tr` or a Turkish system, Home, the preview before an agent starts, the view of a Flow project and the demo show Turkish words. Home finds a state by the word on the screen in both languages (`çalışıyor`, `needs you`), as the sidebar does, and by its code. English screens are as they were.
- **F9 and F10 stay on their side.** In `kovan desk --interactive` a second F9 went from the rail to the terminal, and F10 went from the terminal to the rail, so keys meant for the rail could be typed into an agent. In a trial with random presses that was 10 of 40 letters, and 0 now.
- **One removed folder no longer holds up a workspace.** It stopped the automatic checkpoint of the whole session without a word, and recovery refused everything. Now the others are saved and come back; a pane whose folder is gone opens in the nearest one above, and recovery names it. An odd window name, task or lane set through tmux stops nothing either.
- **The same package twice.** A package holds the time of its commit and not that of the build. Whoever builds the same commit with the same tools can compare one number with that of the published file.
- **Flow: a step whose reply was lost says so.** `seen`, `accept`, `decline`, `started`, `cancel` or `stopped` sent again by the same actor reads "this step is recorded already; look with show", also from another computer. Before, it read like a step that is not allowed. [Lost response](docs/flow.md#see-who-waits-for-whom)
- **What does this agent ask?** `kovan question PIN` prints the question on the screen of Claude Code or Codex: its heading, the command, the choices. It reads only, every row is as it stands there, and it says when something is missing. [Fields](docs/json-api.md#question)
- **A question is not hidden by its own words.** A row inside a dialog of Claude Code that looks like a running turn made KOVAN say WORKING while the dialog waited. It reads NEEDS YOU now.
- **Three questions of Claude Code are no longer overlooked.** A question where several answers can be taken, a new MCP server at the start, and a choice in a pane of 40 columns read NEEDS YOU. Before, KOVAN showed them as unknown or as standby.
- **Hooks work on macOS, too.** `kovan hook` finds its agent there and records its events, `kovan timeline` shows them, and `snapshot` counts the programs of an open tool and their processor time. Before, nothing was recorded on a Mac.
- **An agent behind a shell is seen on macOS, too.** A window opened with `sh -c 'claude; …'` was a plain terminal there. The rules are those of Linux: one agent, in the same foreground job.
- **One agent in one terminal, on macOS, too.** `machine-join PIN --interactive --own-window` opens there with every flag and ends when its agent ends. `kovan snapshot` names the agent process on macOS, and `snapshot --views` lists the open views. `kovan timeline` still needs Linux and says so.
- **The machine desk opens the next terminal after a slow moment.** When the desk's own tmux answered later than three seconds, an opened terminal counted as a failure: the search stayed open, what you typed next was added to it, and further terminals could be refused as "view changed".
- **A list that fits its window again.** When a window changed its size in the moment of a key, the list of a desk or the sidebar kept the old size: rows were cut and the first one could be gone, until the next change of size.
- **A server that does not answer stays in Home.** Its panes keep their rows and read STALE until it answers again. Before, all of them left the list without a word, as if they had ended. Whoever opens Home only then reads that a workspace could not be read. Enter on such a row says that the server does not answer, and Home stays; Enter once more tries all the same, since the server can be only slow; before the first reading is there, Home says that it loads and not that there are no sessions. The panes of a server that has ended leave the list, as before.
- **A desk beside a server that does not answer stays usable.** In `kovan desk --interactive` the rail keeps its rows and reads STALE, and `q` ends the desk. Before, the list gave way to an error, and `q` closed the rail alone: the terminal that did not answer filled the window. When a server does not answer, the rail says so in both languages.
- **A desk opens while another session begins.** Without a session name, `kovan desk` could end at once with "Pane moved or closed", although nothing had moved.
- **Home in a narrow window names each pane.** In 40 columns the list showed the workspace and the program, and the name of the pane was cut away. Now the program makes room, and a long workspace is shortened first.
- **An arrow key stays an arrow key under load.** When the computer came back late, the live view could take an arrow for Escape, which stops an agent, and two letters, although the rest of the key lay there already.
- **Open another machine after one has gone.** When the server behind the open terminal of `kovan desk --machines` ended, Enter on any other row did nothing until the desk was opened anew.
- **Several routes to one computer.** The machine guide shows one line of SSH configuration with which SSH refuses an alias that leads to another computer. [Routes](docs/machines.md#prefer-ethernet-then-wi-fi-then-tailscale)

- **How to update.** After the one command, `kovan` still starts the version that was there before. [The page](docs/install.md#update-from-an-older-version) says how to change over with your sessions open, how to go back, and what to do when the Ubuntu package is there as well.
- **Without colours, and without a mouse.** `NO_COLOR=1 kovan open` reaches a sidebar on a server that is already running. [The keys](docs/keyboard.md#without-a-mouse) now include the way into the sidebar.
- **iTerm2 says when a layout is not saved.** The Sidebar view names the session and the reason. Until now only the sidebar in a terminal did.

## 0.9.0-alpha.5 · desktop candidate (unreleased)

- **A clearer view of each agent.** Claude background shell counts can remain visible through goal, recap, feedback and clear-hint rows. Codex summaries and queued input have separate checks. A question that needs an answer keeps its waiting signal when a permission event follows.
- **Opt-in provider events.** `kovan hook` records bounded facts from Claude Code and Codex. `kovan snapshot` combines them with the screen and returns their sources and times. No hooks are enabled by installation. See [live events](docs/live-events.md).
- **Terminal identity.** [Snapshots](docs/json-api.md#snapshot) report pane and process lifetimes, synchronization and evidence age. Display labels, client bindings, launch correlations and operator scope are explicit options. Linux can provide an application-specific host hint. None of these observations authorizes input.
- **One agent in one terminal, as it really looks.** `machine-join PIN --interactive --own-window` shows colours, attributes and the cursor of the pane, and answers a key at once: on one Linux machine a letter came back after 30 ms (median). It also opens beside KOVAN's own sidebar. Linux only: where KOVAN cannot identify the process, as on macOS, this view refuses input. [Independent keyboard view](docs/cli.md#independent-keyboard-view)
- **The rest of a paste does not run in your shell.** When this view ends in the middle of a large paste, KOVAN throws away what the terminal still sends. If it cannot prove that nothing is on its way, it asks for four digits before it hands the terminal back. Without them it leaves after 30 quiet seconds, and what comes later reaches the shell. Typing quickly, or a letter and Enter in one read, does not count as a paste and does not end the view.
- **Look back without moving anybody.** In a view of its own, Shift+Page Up scrolls back for this view alone. The first key only returns to the present and is not sent; Ctrl-C and a paste are sent. The view stays in the past until you press a key, also when the program clears its screen meanwhile.
- **A view of its own for a shell.** `machine-join PIN --interactive --own-window --follow-pane` stays with the pane while programs come and go. Do not use it for an agent: when the agent ends, the shell behind it would run what was typed for it. A shared join is refused where tmux would move it to another session.
- **A view that fits.** With `--fit` the pane gets the size of your terminal while nobody else looks at it. A narrow view follows the cursor to the side.
- **A view that nobody sees rests.** With `--sight` the program around the view says when it is hidden. Ten views of working agents took 30 percent of one processor core, and 4 percent with nine of them hidden (one Linux machine). A view of a quiet pane rests while you look at it, too, with or without `--fit`: it takes about 1 percent.
- **Know when the picture is the present one.** With `--sight --present` the view says so each time it is shown again, so that a window can hold the keys of a view on another computer until then. A program that waits for this needs a [limit of time](docs/cli.md#independent-keyboard-view).
- **A lighter reading.** `kovan snapshot` asks tmux for all screens in one request. On a server with 31 panes that is 5 programs and 72 ms for one reading (median, one Linux machine), instead of 27 programs with a request for each screen.
- **What did this agent do in the last hour?** `kovan timeline PIN` prints the states of one agent with start and end. It needs the opt-in hooks; what nobody recorded is shown as `unknown`. [Live events](docs/live-events.md#what-the-agent-did-until-now)
- **Is it stuck?** With hooks, `kovan snapshot` reports each open tool, since when it is open, and on Linux how many processes run for it and their processor time. `printed_ms` gives the pane's last output, also without hooks. KOVAN reports the facts and gives no verdict. [What each fact can show](docs/live-events.md#is-it-stuck)
- **APPROVAL means a permission.** Every other open question reads NEEDS YOU (in Turkish SİZİ BEKLİYOR). State codes, filters and exit codes stay the same.
- **A failed turn is no draft.** After a provider error, Claude Code's retry hint is recognized and reported as `last_turn_failed`. The inbox lists it as `turn failed`.
- **Servers of the system's tmux.** KOVAN reads agents on a server that tmux 3.4 or 3.5 started, such as the one in Ubuntu 24.04. To open an agent there you need tmux 3.7 or newer, or KOVAN's own server: `kovan start`. The message says so.
- **Flow: who waits for whom.** `status` and the plain desk list the open steps, the oldest first. [See who waits for whom](docs/flow.md#see-who-waits-for-whom)
- **Flow: a review names its version.** Give `--subject` with a result and with its verification, for example the full commit. A review of another version is refused. A review without a version still counts and reads REVIEWED. [Say for which version](docs/flow.md#say-for-which-version)
- **Replay.** `kovan observe --replay` can say that the work or its base changed after a test or a review. Traces without the new words give the same output as before.
- **Fixed.** Desk and journal locks are released when their owner closes, also when a child process still holds the file. `kovan doctor --smoke` uses a shorter socket path and explains the limit.
- **Task tracking and display.** The Turkish interface distinguishes an idle agent from one waiting for helpers. [Flow](docs/flow.md) alerts the origin once per overdue offer on a scheduler tick. Pane reports distinguish waiting and paused, and waits preserve their deadline across temporary read timeouts.
- **Recovery.** Disable automatic saves with `KOVAN_CHECKPOINTS=off`. Preview old layouts with `kovan checkpoints --clean`. Check [the recovery limits](docs/workspace-recovery.md) before removing any files.
- **Signed releases.** From this release on the owner signs the list of files. The `install.sh` of a release has the public key inside and refuses a missing or wrong signature before it installs anything. An installer made without the key says that the release is not signed. The fingerprint of the key is in the [README](README.md). The source installer below checks the SHA-256 of its pinned source instead. [Check a download](docs/install.md#check-the-signature)
- **Installation.** Build this candidate from the checkout with `bash Install.command`. The network bootstrap verifies the pinned source archive before building. [Installation and removal](docs/install.md) cover both the workspace and demo servers.

### Before you update

- Scripts that read the word APPROVAL from the screen should read the state code instead.
- `flow ... verify` needs the same `--subject` when the result had one.
- New JSON members were added. None was renamed or removed.

## 0.9.0-alpha.4 · distribution candidate

- Preview [Agent State v2](docs/agent-state-v2.md) with `kovan observe`. Inspect
  Claude Code and Codex observations as JSON, list supported states with
  `--catalog`, or replay up to 256 events for one attempt with `--replay`.
  These checks work offline. The default JSON output remains v1.
- The Debian package file is now `kovan_0.9.0-alpha.4-1_amd64.deb`. The package version inside stays `0.9.0~alpha.4-1`. GitHub release assets cannot carry a `~`, so the checksum file now names the file that is actually downloaded.

## 0.9.0-alpha.3 · distribution candidate

- Check the bundled runtime and optional tools with `kovan doctor` or `kovan check-up`. Add `--smoke` for an isolated terminal check or `--json` for a path-free report.
- The sidebar selection returns to the active pane when focus goes back from the sidebar to the pane it left (#45).
- Build an Apple Silicon DMG, a Debian package, native archives and a two-platform npm package. Generate a Homebrew formula and pinned bootstrap script. [Availability and release checks](docs/distribution.md).
- Name `kovan open` after a sidebar goes away: a status bar hint in sessions made by `kovan start` and a message when the sidebar is closed. Nothing reopens on its own (#41).
- Link libevent into the private tmux core and include its license. The Mac runtime uses system libraries.
- The interactive desk's window title follows the pane on the right after a stable `KOVAN • Desk` prefix (`KOVAN_DESK_TITLE` overrides it) and is restored on close (#32).
- **Deployment note.** `desk --interactive` and `desk --operator` now replace the window title set by a launcher. A launcher that finds its desk window by title must start the desk with `KOVAN_DESK_TITLE` set to the text it matches, for example `KOVAN_DESK_TITLE='KOVAN • Teams'`. Otherwise it no longer recognises the open desk (#32).

- Install from source or a native archive with `Install.command`. Build Linux and macOS archives with `make package` and an Ubuntu package with `make deb`.
## 0.9.0-alpha.2 · desktop candidate

- Open a single-server desk read-only by default. Keep detached servers detached, check explicit socket ownership and leave interactive access opt-in.
- Combine terminal state and background activity in one observation, with separate evidence for each. Veto idle dispatch on stale evidence.
- Recognize nested foreground wrappers, scrolled views, running goals and separated Codex progress lines. Add explicit unknown waits and handoff age.
- Include license files on user installation, force UTF-8 output for tmux queries and improve first-use guidance. See [CLI details](docs/cli.md#activity-and-the-read-only-desk).

## 0.9.0-alpha.1 · desktop candidate

- Add a [task desk](docs/flow.md) with scoped enrollment, delivery receipts, explicit starts, questions, reminders, result review and linked retries.
- Add a bounded, opt-in inventory worker, UTC quiet hours and a read-only live task view.
- Make search open in one Enter. Tab returns to the previous pane. Clarify zoom reset, focus and keyboard help.
- Support explicit remote executable paths. Exercise a two-computer network scenario and 100 duplicate-delivery races.
- Publish [desktop coverage](docs/competition.md) alongside the historical comparison.

## 0.8.0-alpha.1

- Add a multi-server desk, SSH endpoint commands, an optional read-only roster and operator-approved task transfers.
- Recognize foreground Bash → Node → Codex on Linux and handle the compact Codex composer while preserving explicit completion.
- Add a user-prefix installer and test exact targeting when another client changes the source window.
- Document the product decisions, rollout sequence and open coordination work.

## 0.7.0-alpha.1

- Inspect blocked, exited and finished panes together with pending handoffs in a read-only inbox.
- Wait for named pane states with a bounded timeout and machine-readable results.
- Hand off tasks with a note and stage, accept or cancel explicitly, and restore titles after a server restart.
- Combine saved inboxes into a local text or standalone HTML overview.

## 0.6.0-alpha.1

- A persistent pane switcher keeps a real client on the right. It groups panes and lets you filter them by group, label or state while keeping the selected pane in view.
- The tmux event watcher now honors cancellation when its renewal timer expires at the same moment. Closing the watcher stops it from starting another wait.

- Build tmux 3.8a from the offline source snapshot and use that binary for all KOVAN operations.
- Bind the sidebar to its original session and window, including when the window is linked.
- Read repository-wide diffs, make whitespace visible and expand detector regression coverage.
- Cache unchanged pane classifications and keep input responsive while scanning.

## 0.5.0-alpha.1

- Click a pane in Home or press Enter to attach and type in its terminal. Press `p` for a read-only preview. From the preview, **Open terminal** attaches and Esc returns to the list.
- Home and the sidebar gained text-size controls for compatible GNOME Terminal sessions on X11, including a button to reset the font size.
- Home can group panes by session and window using a local TOML file. Use `home --groups teams.toml --json` to inspect the grouped inventory without attaching or changing the tmux layout.
