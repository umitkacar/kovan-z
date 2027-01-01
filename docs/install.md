[KOVAN](../README.md) / [Getting started](getting-started.md) · [Türkçe](tr/install.md)

**Ubuntu 24.04 on an Intel or AMD processor, or a Mac with Apple Silicon?** [One command](#install-with-one-command) installs the ready, signed program. Nothing is built.

**Never used a terminal much?** [From zero](from-zero.md) takes you there line by line. This page has every way and every detail.

# Install KOVAN

Use a regular terminal outside tmux. You can try the demo without a model account.

| What you have | How to install | What you need |
| --- | --- | --- |
| Ubuntu 24.04 on x86-64, or a Mac with Apple Silicon | [One command](#install-with-one-command) | `curl` and `ssh-keygen`; no build tools, no administrator |
| A source checkout on Ubuntu or macOS | `bash Install.command` | Rust and native build tools |
| macOS checkout with [iTerm2 preview](iterm2.md#install-with-one-command) | `KOVAN_ITERM2=1 bash Install.command` | Also installs an iTerm2 AutoLaunch entry and Python dependencies |
| A matching native archive | Extract it and run `bash Install.command` | Runtime libraries for the build host |
| Ubuntu 24.04 on x86-64 | [Install the `.deb` package](#install-a-local-ubuntu-package) | Administrator access on the target machine |

[GitHub Releases](https://github.com/umitkacar/kovan-z/releases) has ready-made files for Ubuntu 24.04 on x86-64 and for Macs with Apple Silicon. Everything else is built from source.

[Native package availability](distribution.md) · [Run a check-up](cli.md#doctor-and-check-up)

## Install with one command

For Ubuntu 24.04 on an Intel or AMD processor, and for Macs with Apple Silicon (tried on macOS 26). A Mac has all that it needs. On Ubuntu, `sudo apt install curl openssh-client` brings the two tools that may be missing. Then:

```sh
curl -fsSL https://raw.githubusercontent.com/umitkacar/kovan-z/main/install.sh | sh
```

It installs the ready program of [0.9.0-alpha.25](https://github.com/umitkacar/kovan-z/releases/tag/v0.9.0-alpha.25) for your account alone, under `~/.local`, and asks for no password. It runs a script fetched from the repository, so [read the script](../install.sh) first if you prefer.

1. It looks at the computer. When there is no ready program for it, or a tool is missing, it says so.
2. It fetches the installer of that release and compares it with the digest that the script carries.
3. That installer checks the [owner's signature](#check-the-signature) of the list of files, and the SHA-256 of the archive.
4. Only then it installs KOVAN with its own tmux, and starts the new program once to read its version.

When one of the checks fails, nothing is installed, and the message says why. **At the end stands `Verified installation:` and the path of the program.** Without that line, do not use the copy: run the command again. If the first `curl` cannot fetch the script itself, only `curl` says so.

**What the signature shows, and what not.** It shows that the package is the owner's and whole. That `install.sh` itself is the owner's rests on GitHub and on the address in the line. If you want more than that, take the package by hand and follow [Check the signature](#check-the-signature).

Below it the script prints how to go on:

- **Open KOVAN now.** The last line is a whole command, for example `"/home/you/.local/bin/kovan" home`. Copy it as it stands into a terminal outside tmux; it works at once. On the screen that opens, press <kbd>N</kbd>, a capital letter, to choose Claude Code or Codex, if you have them. KOVAN starts no agent by itself.
- **The word `kovan`.** If this terminal does not know it yet, the script prints an `export PATH=…` line. It changes no shell file. Add that line to `~/.zshrc` (macOS) or `~/.bashrc` (Ubuntu) yourself, for each new terminal.

**Another KOVAN in `~/.local` stays as it is,** with its operator permissions and its open sessions. The new one goes to `~/.local/kovan-0.9.0-alpha.25` beside it, and [Update from an older version](#update-from-an-older-version) says how to change over. To choose the folder yourself, end the command with `| KOVAN_PREFIX="$HOME/.local/kovan-09" sh` in place of `| sh`.

**You know this command from before?** It used to build KOVAN from its source. That way is still there, as [`--from-source`](#install-from-source). The script never goes from the one to the other by itself.

## Install from source

For a computer without a ready program, or if you would rather build it yourself. After installing the prerequisites below, run `bash Install.command` in your checkout, or give the same script the word `--from-source`. It downloads [0.9.0-alpha.25 at 500799ac](https://github.com/umitkacar/kovan-z/commit/500799acb8e4a24cd98a390c88dded6187857fa6), checks the archive SHA-256, builds KOVAN and tmux, and installs under `~/.local`. The installer never edits your shell profile or overwrites an unrelated installation.

```sh
curl -fsSL https://raw.githubusercontent.com/umitkacar/kovan-z/main/install.sh | sh -s -- --from-source
```

If the script says `Cannot fetch` followed by `Nothing was installed`, it could not download the KOVAN source or the tmux archive. Retry later with the latest `install.sh` from the main branch. If the first `curl` fails to fetch the script itself, the script cannot print that message. Look for `Verified installation:` and the executable path before using the new copy.

The command checks the toolchain before downloading, then runs `doctor --smoke`
on the installed binary. On a fresh account the executable is
`~/.local/bin/kovan`. If the default client or bundled core is already present,
the installer selects `~/.local/kovan-<revision>/bin/kovan` instead. Use the
absolute path printed at the end. The old command, operator permissions and
shell profile stay unchanged. To choose the folder yourself, end the command with
`| KOVAN_PREFIX="$HOME/.local/kovan-09" sh -s -- --from-source`. The installer stops on
a checksum mismatch or conflicting files in an explicit prefix.

**Ubuntu 24.04.** Install Git, Rust 1.89+ with Cargo, and the build dependencies. The Rust of Ubuntu 24.04 is older than 1.89; the [Rust installer](https://rustup.rs/) gives a current one.

```sh
sudo apt update && sudo apt install git curl build-essential pkg-config bison libevent-dev libncurses-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
```

Press Enter when it asks.

**macOS.** Use Xcode Command Line Tools and a native toolchain. If `brew` is missing, install [Homebrew](https://brew.sh) first. Skip `rust` if a compatible toolchain is already installed.

```sh
xcode-select --install
brew install rust pkgconf bison libevent
```

On a Mac that has these packages already, `brew install` also upgrades them and everything that depends on them. If you would rather not, skip the second line: the installer names any tool that is missing, and you add only that one.

**Both platforms.** From a clean directory, run the following commands. For an existing checkout, start with the installer.

If the shell cannot find Cargo or rustc, the installer checks `$CARGO_HOME/bin` (by default `~/.cargo/bin`). This adjustment lasts only for the installer. On macOS the source build uses the static libevent archive supplied by Homebrew. The packaged core uses system libraries at runtime.

```sh
git clone --depth 1 https://github.com/umitkacar/kovan-z.git
cd kovan-z
bash Install.command
"$HOME/.local/bin/kovan" demo
```

The [installer](../Install.command) checks the bundled tmux sources, fetches locked Rust dependencies, builds the pair and installs it under `~/.local`. When the Rust dependencies are there from an earlier build, `CARGO_NET_OFFLINE=true bash Install.command` builds without a network. If you want the short command in the current shell, run `export PATH="$HOME/.local/bin:$PATH"`; for each new terminal, add the same line to `~/.zshrc` (macOS) or `~/.bashrc` (Ubuntu). The installer edits no shell files.

To keep another version intact, specify a fresh absolute prefix, for example `bash Install.command "$HOME/.local/kovan-09"`. The 0.9.0-alpha.26 checkout installer can continue an interrupted copy. Run the same installer again: it completes a file at its own target path when all bytes of that file equal the start of the file that belongs there. Every other different file is refused, an empty one too. Use `"$HOME/.local/kovan-09/bin/kovan" --version` to check which copy you are running.

## Check the signature

A release has a list of its files, `SHA256SUMS`, and the owner's signature of that list, `SHA256SUMS.sig`. Together they show that the files are the ones the owner released. Take the key from this repository and not from the place of the download. `ssh-keygen` is part of macOS; on Ubuntu it comes with `openssh-client`.

<!-- release-key -->
The key has the fingerprint `SHA256:Dbc3BOto8JBui3lET8jj9AwXvwK+PLCUwjLO1ZLzh+o`. In the folder with the downloaded files:

```sh
printf '%s\n' 'kovan-release namespaces="kovan-release" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHnFabB+ffgSQRfL9tstxwWZcJf+cxfQBt/PCAbAYR34' > kovan-signers
ssh-keygen -Y verify -f kovan-signers -I kovan-release -n kovan-release -s SHA256SUMS.sig < SHA256SUMS &&
  shasum -a 256 --ignore-missing -c SHA256SUMS
```

Expected: `Good "kovan-release" signature`, and `OK` behind each file that you downloaded. Anything else: do not install. A file without a line of its own is not part of the release. Look at the version in the file names, too: an older release has a good signature as well.
<!-- /release-key -->

The `install.sh` of a release makes the same check before it installs anything. It cannot vouch for itself, so check it here first if you did not get it from this repository. The [one command](#install-with-one-command) carries the digest of that installer and compares it for you. With `--from-source` the script builds a pinned revision and does not use the signature.

## Install a native archive

Match the OS, processor and runtime libraries. The Mac package is for Apple Silicon. It was tried on macOS 26 only; older versions are not proven. Keep the archive and its matching SHA-256 file together. Verify the checksum against a trusted source. The checksum detects corruption and does not authenticate the publisher.

```sh
name="kovan-0.9.0-alpha.26-$(uname -s)-$(uname -m)"
shasum -a 256 -c "$name.tar.gz.sha256" &&
  tar -xzf "$name.tar.gz" &&
  bash "$name/Install.command"
```

If another KOVAN stands in `~/.local` already, it stays as it is, and its open sessions go on. The new one goes to `~/.local/kovan-VERSION`, and the last line of the installer names it.

**On a Mac, after a download with a browser,** macOS may ask whether `tmux` and `kovan` may be opened, once for each. Choose **Open**. The installer waits for that answer. A download with `curl` carries no such mark, and nothing is asked.

On Linux, `sha256sum -c` also works. The archive installer verifies the platform and file hashes before installing. It requires no compiler, Rust, Cargo or network. The binaries dynamically link to system libraries. On macOS use the Apple Silicon archive. On Ubuntu install the runtime packages matching the build host, or use the Debian package to resolve dependencies automatically. To run in place, keep the extracted folder together and use `"$name/release/kovan" demo`.

## Install a local Ubuntu package

For Ubuntu 24.04 on a computer with an Intel or AMD processor. KOVAN runs in the terminal, so the package puts no icon into your applications. [Hive-Z Desktop](../README.md), the window of its own, is in testing and has no download yet.

**1. Download.** Open a terminal with <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>T</kbd>. `dpkg --print-architecture` has to answer `amd64`. These lines make a folder and fetch four files into it: the package, its checksum, the list of all files of the release, and the signature of that list.

```sh
mkdir -p ~/kovan-download && cd ~/kovan-download
release=https://github.com/umitkacar/kovan-z/releases/download/v0.9.0-alpha.26
wget "$release/kovan_0.9.0-alpha.26-1_amd64.deb" \
  "$release/kovan_0.9.0-alpha.26-1_amd64.deb.sha256" \
  "$release/SHA256SUMS" "$release/SHA256SUMS.sig"
```

With a browser instead: the four files stand under **Assets** of [alpha.26](https://github.com/umitkacar/kovan-z/releases/tag/v0.9.0-alpha.26). Save them in one empty folder and open a terminal there.

**2. Check.** Run the lines of [Check the signature](#check-the-signature) in the same terminal. Go on only when you read `Good "kovan-release" signature`, and `OK` behind the package.

**3. Install.** `sudo` asks for the password of your computer and shows nothing while you type it.

```sh
file=kovan_0.9.0-alpha.26-1_amd64.deb
sha256sum -c "$file.sha256" &&
  sudo apt install "./$file"
```

Wait for APT to finish. The notice `N: Download is performed unsandboxed` means APT used root to read the local file. Continue only if installation succeeded. Run this next command separately, after the password prompt has gone.

```sh
/usr/bin/kovan --version
```

The version line should begin with `kovan 0.9.0-alpha.26`.

**4. Open it.** You need no account for this, and no agent.

```sh
mkdir -p ~/my-project && cd ~/my-project
/usr/bin/kovan start
```

On the left you see a list, on the right an ordinary terminal. The line `bash` in the list is this terminal: no agent runs in it yet. The bottom line names the most important keys.

- **Leave it running:** press <kbd>Ctrl</kbd> + <kbd>b</kbd>, let go, then press <kbd>d</kbd>.
- **Come back:** run `/usr/bin/kovan start` in the same folder again.
- **Your first agent:** KOVAN does not bring one along. [Step 5 of From zero](from-zero.md#5-your-first-agent) goes on from here.
- **Only have a look:** `/usr/bin/kovan demo` opens an example with three terminals, without the net.

APT manages `/usr/bin/kovan`, `/usr/lib/kovan/tmux` and notices in `/usr/share/doc/kovan`. A previous user install earlier on PATH can take precedence. Check with `command -v kovan`. The package leaves the system tmux command alone.

## Update from an older version

Look first which version you have: `kovan --version`.

| You have | The way |
| --- | --- |
| 0.9.0-alpha.24 or newer, in a folder of your own such as `~/.local` | [`kovan update`](#with-kovan-update) |
| An older one in `~/.local` | [By hand](#by-hand), once |
| An older one in another folder of your own | [Beside it](#beside-the-one-you-have) |
| The Ubuntu package | [Install the newer `.deb`](#install-a-local-ubuntu-package) over it |

### With kovan update

This command is new in 0.9.0-alpha.24. It has been tried on Linux and on a Mac with Apple Silicon, with releases made for the trial. On Linux a test copy with a lower number has also fetched a published release from its public address and changed to it, while work went on. Nobody has gone from one published version to the next this way yet. If it does not work for you, leave your KOVAN as it is and put the new version [beside it](#beside-the-one-you-have).

1. Type it in a terminal:

   ```sh
   kovan update
   ```

   It asks which version is the newest, fetches that release and checks its signature with the key that is built into your KOVAN. Then it tries the new program in a folder of its own. Until you say yes, your KOVAN stays as it is.

2. Read what it shows, and answer. For example:

   ```text
   Asking which version is the newest …
   Fetching and checking KOVAN 0.9.0-alpha.25 …

   KOVAN 0.9.0-alpha.24 → 0.9.0-alpha.25
   /home/you/.local/bin/kovan
   What runs goes on: servers, agents and open windows stay.
   Change to the new version? y/n:
   ```

   If you have given an operator desk rights with `machine-operator.toml` or `operator.toml`, or limited one with `activity.toml`, each file stands there with what it says. It will hold for the new version as well. Is one of them not right? Answer `n`, end the open desk, change the file, and begin again.

3. After your yes the two programs change places in one step. Nothing has to be closed: servers, agents, shells and open windows run on. Copy the line that refreshes the sidebars, `kovan open --all`, as it is printed: if the word `kovan` starts another copy, the whole path stands there. To restart an open interactive desk, press **F9** to reach the list, then **q**, and open the desk again. In a desk that is only for looking, **q** alone closes it.

**Back to the version before.** The next command changes your KOVAN **at once, without a question,** and needs no network. `kovan update` prints it at its end. Copy it exactly as printed: if `kovan` would start a different copy or is not found, it includes the full path.

```sh
kovan update --back
```

Then refresh the sidebars again. Typing it a second time changes nothing; `kovan update`, with the same path if there was one, goes forward again.

The older version lies in `lib/kovan/` of the same installation, with `~/.local` that is `~/.local/lib/kovan/`, in a folder with its number. Leave that folder alone, and the files named `tmux-…`, `versions` and `turns` beside it: KOVAN needs them.

When `kovan update` stops, it says why. [What the messages mean](troubleshooting.md#build-and-install-problems)

### Beside the one you have

This way fits every installation, and it changes nothing in it. Run the [one command](#install-with-one-command). When a KOVAN lies in `~/.local` already, the new version goes into a folder of its own. Start it by the whole path behind `Verified installation:`, for example `"/home/you/.local/kovan-VERSION/bin/kovan" home`. The word `kovan` can go on starting the older one.

### By hand

**For one case alone:** a version before 0.9.0-alpha.24 that the installer has put into `~/.local`. The recipe moves two files, `bin/kovan` and `lib/kovan/tmux`. A KOVAN that `kovan update` has changed consists of more, and in another folder the paths are not right. There take the way [beside the one you have](#beside-the-one-you-have).

The one command and `Install.command` never replace a program that is there. The one command puts the new version beside it, and the word `kovan` goes on starting the older one. To change over, put the older program aside and the new one in its place. Nothing has to be closed: agents, shells and the tmux server run on, and your records in `~/.local/state/kovan/` stay where they are.

1. Run the [one command](#install-with-one-command). Behind `Verified installation:` it names the new program, here `~/.local/kovan-0.9.0-alpha.25/bin/kovan`. If it is another one, put its folder, without `/bin/kovan`, into the first line here. Both files are copied before anything is moved, so a wrong name or a full disk leaves the older version as it is, and a second run changes nothing:

   ```sh
   new="$HOME/.local/kovan-0.9.0-alpha.25"
   old="$HOME/.local/kovan-before"
   bin="$HOME/.local/bin" lib="$HOME/.local/lib/kovan"
   "$new/bin/kovan" --version && ! cmp -s "$new/bin/kovan" "$bin/kovan" && mkdir -p "$old/bin" "$old/lib/kovan" &&
     cp "$new/bin/kovan" "$bin/kovan.new" && cp "$new/lib/kovan/tmux" "$lib/tmux.new" &&
     mv "$lib/tmux" "$old/lib/kovan/tmux" && mv "$lib/tmux.new" "$lib/tmux" &&
     mv "$bin/kovan" "$old/bin/kovan" && mv "$bin/kovan.new" "$bin/kovan"
   "$bin/kovan" --version
   ```

   The last line has to show the new version. Then see whether the program is complete:

   ```sh
   "$bin/kovan" doctor --json | grep -o '"ready":true'
   ```

   It has to print `"ready":true`. If the version is another one, or if this prints nothing, stop here and do not refresh the sidebars; a message above may say why. The new version is still complete in the folder of the first line. Start it there with `"$new/bin/kovan"`, here `~/.local/kovan-0.9.0-alpha.25/bin/kovan`.

2. Run `"$bin/kovan" open --all` to refresh the sidebars on the KOVAN server. For another server use `"$bin/kovan" -L NAME open --all`. This keeps the widths and focus. If a sidebar has the keys, finish typing, move to a working pane and run the command again. It also opens missing sidebars unless you [turned them off](settings.md). To restart an open interactive desk, press **F9** to reach the list, then **q**, and open the desk again.

   If macOS can no longer identify a sidebar after its old executable was removed, `open --all` leaves it alone, so close that sidebar with **q** and run `kovan open` with the new version.

3. To go back, start `~/.local/kovan-before/bin/kovan`, or move its two files back in the same way. That folder holds one version, the last one that you put aside. When you no longer want it, delete `~/.local/kovan-before/`, and the folder of the new version beside it too.

`machine-operator.toml` and `activity.toml` lie in `~/.local/lib/kovan/`. They stay there, and only a program in `~/.local` reads them. With the Ubuntu package, install the newer `.deb` over the older one instead.

### The Ubuntu package and a copy of your own

The one command does not look for the package. With both on the computer, `kovan` starts the one that comes first on PATH, and on Ubuntu that is `~/.local/bin`. An update of the package then changes nothing that you see. Ask which ones are there:

```sh
type -a kovan
/usr/bin/kovan --version
```

- `type -a kovan`: the first line is the one that starts

Both work on the same sessions and the same records, so you can change over with a session open. To use the package, put your own copy aside:

```sh
old="$HOME/.local/kovan-aside"
mkdir "$old" && mkdir "$old/bin" "$old/lib" &&
  mv "$HOME/.local/bin/kovan" "$old/bin/kovan" &&
  mv "$HOME/.local/lib/kovan" "$old/lib/kovan" &&
  hash -r && kovan --version
```

- `File exists`: `kovan-aside` is there from an earlier time, and nothing was moved. Take another name in the first line
- `hash -r`: a terminal that is open still looks in the old place

`machine-operator.toml`, `operator.toml` and `activity.toml` go aside with your copy; the package does not read them. To use your own copy instead, run `sudo apt remove kovan`.

## Remove KOVAN

KOVAN has no background service and does not edit your shell profile. Removing it means closing its sessions and deleting its files.

1. **Finish your work.** Closing a session ends the agents and shells in it. `kovan start` and `kovan demo` each use a tmux server of their own, named `kovan` and `kovan-demo`. See what is still open:

   ```sh
   core="/home/you/.local/lib/kovan/tmux"
   "$core" -L kovan list-sessions
   "$core" -L kovan-demo list-sessions
   ```

   Put the whole path between the quotes that `kovan doctor` shows beside **Core**.

   `error connecting to` or `no server running on` means that nothing is open there. A demo that you left with **Ctrl-b d** is still open.

   The next lines end every session on the servers named `kovan` and `kovan-demo`, also those of another KOVAN on this computer. Look at `list-sessions` first. Then close what is listed:

   ```sh
   "$core" -L kovan kill-server
   "$core" -L kovan-demo kill-server
   ```

   Do this before step 2, because step 2 deletes the program it needs. Sessions you opened with your own tmux are not affected. Close a KOVAN sidebar there with **q**.

2. **Delete the program.** For the default prefix these are all its files. With another prefix, replace `~/.local`.

   | Path | Contents |
   | --- | --- |
   | `~/.local/bin/kovan` | The client |
   | `~/.local/lib/kovan/` | The tmux core; after `kovan update` also the version before and what belongs to it; and `machine-operator.toml`, `operator.toml` or `activity.toml` if you created them |
   | `~/.local/share/doc/kovan/` | Licenses and notices |

   The installers keep an existing copy and may have added `~/.local/kovan-VERSION/`, or `~/.local/kovan-REVISION/` when it was built from source. Each such folder holds one complete installation. For the Ubuntu package run `sudo apt remove kovan` instead. On macOS with the iTerm2 preview, first run its own [uninstall command](iterm2.md). It takes the AutoLaunch entry away.

3. **Decide about your records.** `~/.local/state/kovan/` (or `$XDG_STATE_HOME/kovan/`) holds handoff notes, Flow records and saved workspace layouts with folder paths and window names. An upgrade needs them. Delete the folder only if you no longer want them.

4. **Clear what is left over.** The installers keep their download in a folder named `kovan-one.*`, `kovan-install.*` or `kovan-source.*` in your temporary directory. When `kovan update` has fetched a release, it names its folder there, `kovan-update-…`. `~/.cache/kovan/` holds only empty lock folders.

## Build and verify packages

Run on the target OS and CPU. Add Python 3.9+ and jq to the source prerequisites. On Ubuntu, `make check-deb` also needs `dpkg-dev`, `binutils` and the GNU core utilities. Use a clean native checkout, without cross-compilation overrides.

```sh
cargo fetch --locked
make check-package
make check-deb
```

- `make check-package`: build and test the native archive
- `make check-deb`: Ubuntu only, also build and test the Debian package

Use `make package` or `make deb` for packaging alone. Each output in `target/dist/` has a separate SHA-256 file. The packages hold the time of the commit and not that of the build, so a second package from the same executables is the same file, byte for byte (set `SOURCE_DATE_EPOCH` for another time). The [package builder](../scripts/package.py) includes the Rust program, tmux core, notices and dependency licenses. [Package tests](../tests/package.sh) exercise a disposable tmux server and install under a temporary home. Debian validation extracts files without changing the host package database.

Ubuntu 24.04 x86-64 and macOS 26.6.2 arm64 were used for native package tests. The Mac test included a read-only DMG installation. The Mac package of 0.9.0-alpha.8 is signed with a Developer ID and notarized by Apple. A separate Mac without developer tools, a macOS older than 26 and an Intel Mac remain unverified. See [distribution and health checks](distribution.md).
