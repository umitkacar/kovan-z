# Worktrees

**A folder and a branch for one agent alone.** Two agents in one folder can overwrite each other's files. In a git worktree each has files of its own, out of the same repository.

## See it

It is off until you turn it on, once, at a terminal:

```sh
kovan settings worktrees use
kovan launch claude "$PWD" "Fix the login page" --worktree login
```

You read where the folder will stand, the name of the branch and what does not come along. **Enter** makes it and starts the agent there.

```sh
kovan worktrees
kovan worktrees remove login
```

## Take one away

The branch stays, with every commit on it. KOVAN reads every file that git knows before it takes a folder away. When something would be lost, the folder stays and you read what it is: a change, a new file, a program that works in it. Ignored files are deleted only when you name them with `--drop`.

## What it does not do

- **It does not hold an agent in.** An agent runs with your rights and can leave its folder.
- **It brings nothing along that git does not know:** no `node_modules`, no `.env`, no change that is not committed.
- **It runs no hook and no filter.** A file of Git LFS comes as its pointer.
- **It never deletes a branch and never uses force.**
- **It keeps files apart, not ports, databases or accounts.**

<!-- made by scripts/docs-graph.py -->

## Near it

- It is part of: [Launch](launch.md). A new agent in a folder with a task. You see everything before anything starts.
- It leads to: [Review](review.md). Read a change in the terminal, open the pull request, bring the comments to the agent.

| | |
| --- | --- |
| **Commands** | [`kovan worktrees`](../cli.md) |
| **Go deeper** | [An agent in a worktree of its own](../worktrees.md) |
| **In the code** | [`src/worktree.rs`](../../src/worktree.rs) · [`src/worktree/make.rs`](../../src/worktree/make.rs) · [`src/worktree/away.rs`](../../src/worktree/away.rs) · [`src/worktree/links.rs`](../../src/worktree/links.rs) · [`src/worktree/tests.rs`](../../src/worktree/tests.rs) · [`src/mux/worktrees.rs`](../../src/mux/worktrees.rs) |
| **Proved by** | [`worktrees.rs`](../../tests/worktrees.rs) |

[Map of KOVAN](README.md)

<!-- end -->
