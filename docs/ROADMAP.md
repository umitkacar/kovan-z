[Master guide](MASTER-GUIDE.md) / [Backlog](BACKLOG.md)

# Roadmap

Released version 0.9.0-alpha.20 · 30 December 2026. The [backlog](BACKLOG.md) records what each trial covered.

## What works

| Area | What you can do |
| --- | --- |
| Desktop | [Install from a release](distribution.md) on Ubuntu 24.04 x86-64 or macOS on Apple Silicon. [Seven fixes](BACKLOG.md#seven-user-reports) cover sidebars, shell names, setup and testing. |
| Agents | [Launch and wait](workspace-recovery.md#know-whether-the-agent-has-begun) for an agent to begin. [Flow](flow.md) tracks receipt, start, questions and review separately. |
| Review | [Open a pull request](cli.md#open-a-pull-request). An agent can [wait for comments](cli.md#comments-for-the-agent-that-opened-it) on a pull request it selects. |
| Computers | [Switch over SSH](machines.md#navigate-across-machines). The desk reconnected after [eight Linux guest restarts](https://github.com/umitkacar/kovan-z/blob/0ff735563647177c27851131315900051e0df92f/docs/BACKLOG.md#L40). Input during a disconnect can be lost, or arrive when the line is back. |
| Recovery | [Restore a saved layout](workspace-recovery.md#after-a-crash) in fresh shells. You decide which agents to resume. |
| Phone | A [physical iPhone trial](comparison.md#kovan-09--20) confirmed Allow, Deny and Stop once each in the separate app. |

## New since 0.9.0-alpha.12

- The [interactive desk](desk.md#why-are-there-two-lists) shows a single list by default. Press **F9** then **w** to see the whole window.
- The [machine desk](machines.md) shows the time of the last successful SSH inventory. If the connection drops, check the remote pane before typing again. A timestamp cannot confirm that your last keystroke arrived.
- **Keys that come in time**, in the desk and in a [view of one pane](cli.md#independent-keyboard-view): what you type no longer waits for a whole picture after each letter.
- **Copies that reach your clipboard**, once you have [switched that on](cli.md#settings).
- **One text for one agent**: [`kovan say`](cli.md#say) hands it over only while the agent rests with an empty box, and answers `sent`, or `not_sent` with the reason.
- **A line typed while the connection stands still** for a second no longer ends a [view of one pane](cli.md#independent-keyboard-view). It stands at the next prompt, and your next Enter runs it.
- **An agent on another computer** whose last turn ended at an error reads TURN FAILED on the [machine desk](machines.md) too, when KOVAN over there knows it as well.
- **A KOVAN of a program's own** beside yours: it can be given a [place for its files and a socket for its server](settings.md#where-files-go).
- **Modules, on Linux**: [`kovan modules --json`](cli.md#modules) lists the programs that you have added to your own list and says whether each one answers. [Write a Hive-Z module](modules.md) shows how to make one.
- **A Codex that you have scrolled up** reads UNKNOWN and no longer NEEDS YOU for that alone.

## What is left

- **Open work** includes supervising tasks from the [machine rail](comparison.md#roadmap-to-lead) and installing by name through [Homebrew](distribution.md#which-path-should-i-use).
- **Network.** The [application outage test](network-test.md#manual-application-outage) keeps SSH up. When the line to another computer goes silent, press nothing. Between two virtual Linux computers with 0.9.0-alpha.13 every packet was lost for 2 to 12 seconds: a key typed in the silence arrived when the line was back, 22 of 22 times, and answered the question that stood there by then. A KOVAN that refuses such a key is the next work. [Still to show](comparison.md#kovan-09--20) with a release: loss in one direction, a changed address, a Mac at one end and a real Wi-Fi.
- **Other gaps.** The [published trials](comparison.md#where-kovan-leads-and-where-it-trails) leave Mac reboots and multiple Macs untested. The [phone record](https://github.com/umitkacar/kovan-z/blob/0ff735563647177c27851131315900051e0df92f/docs/BACKLOG.md#L32) confirms reading over mobile data. Typing there remains unconfirmed.
- **Performance** remains open. KOVAN led in none of the [three trials against Herdr](comparison.md#measured-side-by-side). Open comparisons include [SSH connection reuse](machines.md#one-connection-that-the-desk-keeps) and restoring from a single prompt under the [same protocol](competition.md#how-to-measure-a-lead).

[Desktop comparison](competition.md) · [historical matrix](comparison-archive.md)
