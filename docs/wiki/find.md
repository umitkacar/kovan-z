# Search in what lies above

**A word in everything that a pane has written, also in the thousands of lines above its screen.** Where was that error, an hour ago? You type it and go from one place to the next.

## See it

```sh
kovan -L kovan find PIN
```

`PIN` is the full address of the pane, from `kovan -L kovan snapshot`. For a shell, or for whatever runs in the pane, add `--follow-pane`. Then type. The newest match is shown at once.

| Key | What it does |
| --- | --- |
| Enter | The next match above, the older one |
| Ctrl+N, or Shift+Enter where your terminal tells it | The next match below, the newer one |
| Up, Down, the wheel, Page Up, Page Down, Home, End | Move without a search |
| Ctrl+U | Empty the field |
| Ctrl+R | Read the pane anew, and stay at the same line |
| Escape | Back |

`3 / 17` counts from the newest, so a number stays while older lines are still read. `3 / 17+` says that they are.

## Good to know

- **Small letters find both, a capital letter means itself.** The four letters i of Turkish count as one, as long as you type small ones.
- **A line over several rows is one line.** A match may lie in two rows, and a line that you copy comes out whole when your terminal is as wide as the pane.
- **It shows the moment in which it began** and says when that was. New lines come with Ctrl+R.
- **You can search while it still reads.** The newest lines stand there at once. With 100,000 lines of 100 letters it took about 3 seconds to have them all, on one busy Linux computer.

## What it does not do

- **It never writes into the pane.** It is a program of its own and sends no key: what you type here goes into its field alone, whatever happens to the line between you and the computer.
- **It moves nobody else's view.** It does not use the copy mode of tmux.
- **It keeps no list of what you looked for,** and the word stands in no list of processes.
- **An editor or a pager keeps its own lines.** tmux has none of them then. KOVAN says so and shows the screen.
- **It reads what tmux still has.** Lines beyond the `history-limit` of the server are gone.
- **It cuts a line without an end.** One line over more than 5,000 rows is searched in parts, and a match that lies just over such a cut is not found.

<!-- made by scripts/docs-graph.py -->

## Near it

- It reads: [Server and session](server.md). The tmux server that owns your terminals. They live on when the window closes.
- It reads: [Snapshot](snapshot.md). All panes of a server in one reading, as JSON: who it is, its state, why, and when it was read.

| | |
| --- | --- |
| **Commands** | [`kovan find`](../cli.md#find) |
| **Go deeper** | [CLI reference](../cli.md) |
| **In the code** | [`src/mux/find.rs`](../../src/mux/find.rs) |
| **Proved by** | [`find.sh`](../../tests/find.sh) |

[Map of KOVAN](README.md)

<!-- end -->
