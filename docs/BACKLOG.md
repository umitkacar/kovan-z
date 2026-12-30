[Roadmap](ROADMAP.md) / [Master guide](MASTER-GUIDE.md) / [Testing](testing.md)

# Agent coordination backlog

[Flow](flow.md) keeps one queue under one trusted account. A second computer can use it over SSH. A task can reach an inbox without anyone starting it.

## Priority and acceptance

| ID | Priority | What the checks show |
| --- | --- | --- |
| A01 | P0 | On Linux, KOVAN recognizes a [foreground Bash → Node → Codex chain](terminal-guide.md#start-with-the-terminal-you-know). A [draft](../tests/report.sh) overrides an idle report. |
| A02 | P0 | [Flow](../tests/flow.sh) sees a worker go from working to idle and marks it stale on disconnect. |
| A03 | P0 | Without a fresh, eligible worker with room for the task, [assignment waits](flow.md#a-first-task). |
| A04 | P0 | [Duplicate submissions](../tests/flow_race.py) with the same ID and arguments produce one job. |
| A05 | P0 | [Quiet hours](flow.md#see-who-waits-for-whom) mute watch output. Listing mail leaves it unread. |
| A06 | P0 | The worker records [seen, accepted and started](flow.md#record-actual-progress) separately for each attempt. |
| A07 | P1 | For accepted or running work, the [next tick](flow.md#see-who-waits-for-whom) after five minutes without a heartbeat alerts once per stall. An unaccepted offer gets `unopened`. An unanswered question stays open. |
| A08 | P1 | A [reviewer in a separate enrolled pane](flow.md#record-actual-progress) checks the result. This cannot prove two people took part. |
| A09 | P1 | [Questions, answers and results](../tests/flow.sh) stay with their task and attempt. |
| A10 | P1 | When one host disconnects, the [desk](machines.md#start-locally) keeps the others available. A [roster entry](machines.md#optional-roster) grants no access. |
| A11 | P2 | The [opt-in worker](flow.md#opt-in-inventory-worker) runs inventory only. The operator can pause it. |
| A12 | P2 | The [iPhone trial](comparison.md#kovan-09--20) covered decisions and reconnects. The [app](https://github.com/umitkacar/kovan-z-app) ships separately. |
| U01 | P1 | [Keyboard and mouse checks](../tests/experience.py) distinguish the highlighted row from the pane receiving input. |

After work starts, cancellation waits for a stop confirmation or a result. After five minutes without a reply, the [next tick](https://github.com/umitkacar/kovan-z/blob/0ff735563647177c27851131315900051e0df92f/src/mux/machines/flow.rs#L1839-L1860) marks the job cancelled, frees the slot and records one `unconfirmed_stop`. The worker may still be running. A late result stays with its original attempt.

## Evidence against the checks

- **Delivery under contention** passed [100 local races](competition.md#local-contention-trial). [Lost-reply trials](https://github.com/umitkacar/kovan-z/blob/0ff735563647177c27851131315900051e0df92f/docs/BACKLOG.md#L38) included 125 requests from Mac to Linux, 60 in reverse and 100 between Linux hosts. No job was lost or started twice. One uninterrupted request timed out after seven seconds for unknown reasons. [Retrying the same ID](flow.md#see-who-waits-for-whom) left one job.
- **Reconnection** worked in the [Linux application outage trial](competition.md#two-computer-trial) and across [three Linux server restarts under a Mac desk](https://github.com/umitkacar/kovan-z/blob/0ff735563647177c27851131315900051e0df92f/docs/BACKLOG.md#L40), even with reused pane numbers.
- **[Eight Linux guest restarts](https://github.com/umitkacar/kovan-z/blob/0ff735563647177c27851131315900051e0df92f/docs/BACKLOG.md#L40)** on one physical host included four orderly reboots and four hard resets. The guest’s row returned within two seconds of the first successful login. The new pane received nothing before reselection. In six rounds, control messages reached a third guest once and in order. The [desk](machines.md#start-locally) does not report how much input was lost.
- **Recovery after a [server kill](comparison.md#roadmap-to-lead)** rebuilt 40 Linux workspaces. 38 layouts matched exactly. Two lacked one sidebar each. One six-pane Mac workspace was rebuilt. Resuming a real agent after a computer reboot remains untested.
- **[Phone trials](https://github.com/umitkacar/kovan-z/blob/0ff735563647177c27851131315900051e0df92f/docs/BACKLOG.md#L32)** confirmed typing on a home network and reading over mobile data. An [iPhone 12 Pro](comparison.md#kovan-09--20) ran Allow, Deny and Stop once each.

## Seven user reports

The numbers are those of the repository before 0.9.0-alpha.21.

| Report | Change in alpha.12 |
| --- | --- |
| #435 | The [sidebar width](../tests/window_sidebar.sh) follows the session preference and fits the window. |
| #437 | [Home](../src/mux/home.rs) and the [desk](../src/mux/home/desk.rs) show the [name you gave a shell](desk.md#label-a-pane). |
| #438 | [`kovan start NAME`](../tests/window_sidebar.sh) renews KOVAN’s sidebar hook and preserves personal and inherited hooks. |
| #439 | The [Ubuntu guide](troubleshooting.md#session-and-target-errors) explains when to use the bundled tmux client. |
| #440 | The [server test](../tests/still_server.rs) uses `LC_ALL=C` for `kill` so a stopped server resumes in a Turkish environment. |
| #441 | [`kovan open --all`](../tests/open_all.sh) refreshes sidebars in place and leaves the focused one alone. |
| #447 | A [moved sidebar](../tests/moved_sidebar.sh) follows its window even when the original session ends. |
