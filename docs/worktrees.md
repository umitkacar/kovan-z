# An agent in a worktree of its own

Two agents in one folder can overwrite each other's files. git has an answer to that: a *worktree*, a second folder with files of its own and a branch of its own, out of the same repository. KOVAN can make one for an agent, show them, and take one away when nothing in it would be lost.

**It is off until you turn it on.** You do that at a terminal, once:

```bash
kovan settings worktrees use
```

[The switches](cli.md#settings) say who else can forbid it. Listing and taking away work while it is forbidden.

## Start an agent in one

```bash
kovan launch claude ~/code/shop 'Fix the login page' --worktree
kovan launch claude ~/code/shop 'Fix the login page' --worktree login
```

The name is yours or comes out of the task, and without a task out of `--session` or of the agent: `a-z`, `0-9` and `-`, at most 40. Before anything is made you read where the folder will stand, the name of the branch and the commit it begins on, how large the files are, and what does not come along. Enter makes it and starts the agent there.

- The folder is `.local/share/kovan/worktrees/REPOSITORY-xxxxxxxx/NAME` in your home. The branch is `kovan/NAME`.
- When you name a folder below the root of the repository, the agent starts in the same folder of the new worktree.
- Your files, your index and your stash stay as they are. New in your repository are the branch, and git's own folder for the worktree.
- With `--yes --wait --json` a script starts one. The answer has `worktree` with `name`, `path`, `branch`, `base` and `links`.

**What does not come along:** changes that are not committed, new files, everything that git ignores (`node_modules`, `.env`, build results; [a link](#heavy-folders-as-links) can stand in for a heavy folder), local settings of the agent such as `.claude/settings.local.json`, and what stands in the folders above your repository, such as a `CLAUDE.md`. The agent may ask again whether it can trust the folder.

**No hook and no filter runs** while KOVAN makes it. A file of Git LFS comes as its small pointer.

**git of the agent stays in the worktree.** `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE` and names like them are taken out of its environment. Settings that you give to git with `GIT_CONFIG_*` stay.

KOVAN makes none, and says why, for a bare repository, one with submodules, a partial clone, a sparse checkout, one without a commit, in the middle of a merge or a rebase, when the repository belongs to another account, or when the name is taken.

## Heavy folders as links

A new worktree has no `node_modules` and no `.venv`, and filling them again takes time and room. KOVAN can put a link there to the folder that you have already. That is a switch of its own, forbidden until you turn it on:

```bash
kovan settings links use
kovan launch claude ~/code/shop 'Fix the login page' --worktree --link node_modules
```

Name each folder, from the root of the repository. There is no list that KOVAN takes by itself.

**A linked folder is ONE folder with two names.** What the agent does in it, it does to yours: `npm install` changes it, and `npm ci` empties it first. `rm -r node_modules/`, with the slash behind it, empties it for good. `pip install -e .` through a linked `.venv` makes the Python of your checkout take the agent's code. For a task that changes the packages leave the link out.

**A rule to keep: link what others have written and you have only installed, and nothing that a build has written.**

When the worktree goes, the link goes, and never the folder that it points to. When something else stands in the place of the link by then, the worktree stays and says so.

KOVAN makes no link, and says why, when

- git knows files in the folder, or would not ignore a link of that name. The rule `node_modules/`, with a slash, is for folders alone: git would take the link for a new file, and an agent could commit it. A line `/node_modules` in a `.gitignore` that is committed, or in `.git/info/exclude`, helps;
- the folder leads back into your checkout, as a workspace of npm does, a Python package that is installed with `-e`, and the `vendor` of PHP's composer. The agent would then test your code and not its own. KOVAN looks at the first two levels and at what Python has written down in `site-packages`, and no deeper. A package of Node that looks for the project two folders above itself finds your checkout; KOVAN cannot see that;
- cargo or CMake keeps there what it has built (`target`, `build`). Such a tool goes by times: after the agent has built, your own `cargo run` in your checkout would start the agent's program and say nothing. That holds for `make` and others as well, and KOVAN does not know every one of them: link packages, and no results of a build;
- a repository of its own stands in it, down to two levels;
- it is a link itself, or one stands on the way to it;
- it is `.git`, or its name looks like keys or passwords, such as `.env`;
- it holds KOVAN's own folder for worktrees.

## See them

```bash
kovan worktrees
kovan worktrees --all
```

The first shows those of the repository in which you stand, the second all that KOVAN has made, whatever the repository.

git keeps the list; KOVAN keeps none. `--json` prints `version`, `worktrees` and `without_repository`. Each worktree has `name`, `path`, `repository`, `branch`, `state` (`ready`, `not_finished`, `locked`, `gone` or `not_kovan`) and `by_kovan`. One whose repository has moved is named and left alone.

## Take one away

```bash
kovan worktrees remove login
```

**The branch stays, with every commit on it.** KOVAN never deletes a branch and never uses force. It takes away only what it has made itself.

It looks first, and reads every file that git knows. The worktree stays, with the reason and the names, when there is

- something changed, new, or hidden from git by a mark (`skip-worktree`, `assume-unchanged`),
- a file of a filter that is not on the disk what git keeps, such as a notebook whose results are stripped,
- a rebase, a merge or the like that has stopped half way,
- a repository of its own in one of its folders,
- a program that works in it, or a lock of somebody else.

Two things are deleted only when you name them:

| Option | What it allows |
| --- | --- |
| `--drop PATH` | Ignored files at or below PATH, such as `--drop node_modules`. They are nowhere else and do not come back |
| `--drop-commits` | Commits that no branch holds, for example from a detached HEAD |

Then it shows what goes and asks. `--yes` answers for a script. It does not answer when a file below `--drop` looks like a key or a password by its name, or when a repository stands there: that needs a person at a terminal. Exit code 4 means that nobody said yes and nothing was taken away.

A start that was cut off, by a crash or a full disk, is listed as `not finished`. The same command takes it away.

## What KOVAN cannot do for you

- It does not hold an agent in. An agent runs with your rights: it can leave its folder, and it can type `git worktree` itself.
- It sees programs whose current folder is in the worktree, and only those of your account. An editor that was started elsewhere and has a file of it open is not seen.
- Between the last look and the removal lies a short moment. An ignored file that is born in it goes along.
- A Python environment that is active in your shell comes along (`VIRTUAL_ENV`, `PYTHONPATH`). When your project is installed in it as "editable", tests in the worktree run against your old folder. Start KOVAN from a shell without it.
- Two worktrees keep files apart, not ports, databases or accounts.
