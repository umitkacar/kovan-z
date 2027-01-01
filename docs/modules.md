# Write a Hive-Z module

On Linux, `kovan modules --json` lists the modules you registered. For each enabled program that passes its file checks, KOVAN starts a short `hello` request. This runs code with your account’s privileges. Review the program before enabling it. A matching hash alone cannot establish trust.

## Answer `hello`

Start in a new shell with an unused module directory. Keep the same shell for the steps below.

```sh
umask 077
mkdir ~/mesh-sundial
mkdir ~/mesh-sundial/source ~/mesh-sundial/active ~/mesh-sundial/data
mkdir -p ~/.config/kovan
chmod 700 ~/.config/kovan
```

Save this example as `~/mesh-sundial/source/__main__.py`.

```python
import json
import sys
from pathlib import Path

if sys.argv[1:] != ["hello"]:
    sys.exit(2)

print(json.dumps({
    "contract": "mesh.module/1", "name": "mesh-sundial", "version": "1.0.0",
    "data": str(Path(sys.argv[0]).parent.parent / "data"), "data_schema": 1,
    "profile": "personal-local", "identity": "label", "reaches": "this-computer",
    "capabilities": ["sundial"], "needs": [], "uses": [], "leaves": [],
    "requires_core": False, "pane_input": False, "view": False
}))
```

KOVAN runs `/usr/bin/python3 -ISB /absolute/path/active/mesh-sundial.pyz hello` from `active/` with no input. It supplies only `HOME`, `PATH=/usr/bin:/bin` and `LANG=C.UTF-8`. It discards standard error and ends the process group after the request. Exit 0 within two seconds. Print one UTF-8 JSON object **on a single line ending in one LF**, at most 65,536 bytes including the LF. Never repeat a key. Keep discovery free of record reads, writes and prompts. Exit 4 for an incompatible runtime or 5 if your program cannot read a newer data format.

- Names start with `mesh-`. The suffix must match `[a-z][a-z0-9-]{0,47}` and appear in `capabilities`. Only that capability is exposed. Keep `data_schema` at 1 and the profile, identity, reach and Boolean values as shown. Unknown reply fields are ignored.
- Use three decimal version components, optionally followed by `-` and a suffix of lowercase ASCII letters, digits and dots. Limit the version to 64 bytes.
- Each list allows up to 32 unique entries. Keep `uses` empty. List required modules by name and contract major in `needs`, for example `mesh-calendar/1`. Cycles stay unresolved. In `leaves`, name programs whose settings still contain an entry for this module. Use the suffix pattern for each program name and capability.

## Offer a count (optional)

If your module keeps messages, KOVAN can ask it how many wait. Add `"counts": ["unread"]` to your `hello` reply. When someone runs `kovan modules count mesh-sundial --json`, KOVAN sends `hello` first and then starts your program again with `sundial count --json`. With `--as LABEL`, the arguments are `sundial count --as LABEL --json`. The example above exits 2 for these, so handle both forms before you offer the count.

Print `{"unread": 3}` as one line ending in one LF, with no other field, and exit 0 within two seconds. Use a whole number from 0 to 999999. Without a label, count the messages of all labels together. For a label nobody uses, answer 0. Only count: change no record and mark nothing as read. If you cannot tell the number, exit with a code other than 0. KOVAN then reports it as unknown, never as 0. See [fields and reasons](json-api.md#modules-count).

If your module also keeps questions put to several names, it can offer three numbers about them. Add `"questions"` to `counts`, with or without `"unread"`. For `kovan modules questions mesh-sundial --json` KOVAN sends `hello` first and then starts `sundial questions --json`. Print `{"waiting": 0, "unhandled": 1, "newer": 1}` as one line ending in one LF, with these three fields alone, and exit 0 within two seconds. Each is a whole number from 0 to 999999, for all labels together and all three at the same moment: `waiting` counts questions whose wait is still open, `unhandled` those whose wait has ended and whose result the asker has not marked (a wait that the asker ended early counts as marked), `newer` single answers that came after the end and are not marked yet. Put no text, title or name into it and change no record. If you cannot tell one of them, exit with a code other than 0. See [fields and reasons](json-api.md#modules-questions).

Two more summaries work in the same way, each with its own word in `counts`. The example above exits 2 for these as well, so handle each form before you offer it:

- **`"turns"`, if your module keeps tasks.** KOVAN starts `sundial turns --json`. Print `{"assign": 0, "submit": 2, "attach_evidence": 0, "review": 1, "resubmit": 0, "close": 0}`. Count each open task once, under the step that it waits for now, and no task that is over. See [fields](json-api.md#modules-turns).
- **`"recent"`, if your module keeps decisions and replies.** KOVAN starts `sundial recent --json`. Print `{"decisions": 26, "posts_24h": 1, "replies_24h": 3}`: all decisions, and how many new ones and how many replies the last 24 hours have brought. This is not about what somebody has read. See [fields](json-api.md#modules-recent).

The rules are those of the questions: one line with these fields alone, whole numbers from 0 to 999999 for all labels together and of the same moment, exit 0 within two seconds, no text in it, and no record changed. Write each number without a point, `2` and not `2.0`: if one of them is not right, KOVAN takes none. If you cannot tell one of the numbers, exit with a code other than 0.

### Say when an operation wants a plan

A module can offer an operation and allow it only with a plan. It still answers `hello` and is `ready`. Say in the same reply what holds for each word of `counts`:

```json
"access": {"unread": "allowed", "questions": "plan_required"}
```

KOVAN does not start your program for an operation that says `plan_required`. It shows no number and gives `plan-required` as the reason. Without the field, or with any other word, the operation is `unknown`, and KOVAN asks for it as before. Decide again in your program each time: this field tells people what to expect and guards nothing.

If the answer has changed since `hello`, print `{"access": "plan_required"}` as one line ending in one LF and exit with 6. KOVAN takes 6 for this only together with that line. Use 6 for nothing else, as 4 and 5 in `hello` have their own meaning.

## Build, register and check

For an optional version preview, save an uncompressed `module.json` in `source/` before you build.
It holds at most 2,048 bytes and exactly two fields, for example
`{"name":"mesh-sundial","version":"1.0.0"}`. The name must match the archive filename
without `.pyz`. Use the same version format as for `hello`. An older archive without
this member shows “not stated”. If the file is there but not valid, `add` refuses the
program. Keep `display.json` separate. The version is the
program author's statement. KOVAN never starts the program to obtain it.

Optionally add an uncompressed `display.json` in `source/` (2,048 bytes maximum). Include exactly `en` and `tr`, each with a plain-text `title` (48 bytes maximum) and `summary` (180 bytes maximum). Without valid display text the page shows the module name.

```sh
python3 -ISB -m zipapp ~/mesh-sundial/source -o ~/mesh-sundial/active/mesh-sundial.pyz
sha256sum ~/mesh-sundial/active/mesh-sundial.pyz
```

## Manage the list

From your own terminal run `kovan modules add "$HOME/mesh-sundial/active/mesh-sundial.pyz"`.
Check the path, reported version and digest. Confirm to add the program switched off.
`kovan modules on mesh-sundial` asks separately. Confirm only if you trust the
program to run with your rights whenever KOVAN checks the list. Enter cancels.
Use `kovan modules --json` to see the result.

Use `kovan modules off mesh-sundial` even if the program is gone. It needs no
terminal. Then `kovan modules forget mesh-sundial` removes the entry after
confirmation. Neither command removes the archive or its records.
Adding, enabling and forgetting require a terminal and no agent in the process
ancestry. This helps prevent accidental changes. A program running as your account
can still edit your files directly.

After an update run `add` again at the same path. Compare the old and new
digests. A retained matching archive may supply the previous version. Approval
leaves the new program off until you enable it. Adding the identical archive
keeps its current state. To move it, first switch it off and forget its old entry.
If the list changes during a prompt, start again. Rewriting may change order
and spacing. Exit 0 indicates success or no change needed, 1 cancellation or
failure, and 2 incorrect arguments for an editing command.

### Editing by hand

This takes the place of `kovan modules add` and `on`. If you have used `add`, your entry is in the list already. Do not add it a second time: KOVAN refuses a list that has one name twice.

In `~/.config/kovan/modules-v1.json`, add your entry to `modules`. Preserve existing entries. Use only the fields shown. Replace both placeholders with the physical absolute path and the archive’s SHA-256 in lowercase hex.

```json
{
  "version": 1,
  "modules": {
    "mesh-sundial": {
      "enabled": false,
      "path": "/absolute/path/active/mesh-sundial.pyz",
      "sha256": "REPLACE_WITH_64_LOWERCASE_HEX_DIGITS"
    }
  }
}
```

If another module already stands in the list, the file has two entries with a comma between them. Here that is `mesh-calendar`; its entry stays as it was.

```json
{
  "version": 1,
  "modules": {
    "mesh-calendar": {
      "enabled": true,
      "path": "/absolute/path/mesh-calendar/active/mesh-calendar.pyz",
      "sha256": "REPLACE_WITH_64_LOWERCASE_HEX_DIGITS"
    },
    "mesh-sundial": {
      "enabled": false,
      "path": "/absolute/path/mesh-sundial/active/mesh-sundial.pyz",
      "sha256": "REPLACE_WITH_64_LOWERCASE_HEX_DIGITS"
    }
  }
}
```

A placeholder left at `sha256` in one entry makes KOVAN refuse the list for every module.

If you wrote the list in an editor outside the shell above, others may be able to read the file. KOVAN then refuses the whole list. Open it to yourself alone:

```sh
chmod 600 ~/.config/kovan/modules-v1.json
```

Keep the list within 65,536 bytes and 32 modules. Give each module a separate directory. Never use your home, an ancestor of it or a folder inside another module. Avoid links. Use private directories and ordinary, single-link files owned by you (mode `0600` for the list and archive). Parent directories must belong to you or root and be writable by neither group nor others. Limit the archive to 16 MiB.

Run `kovan modules --json`. Expect `disabled`, then set `enabled` to `true` and run again. Expect `ready`. Review changes before replacing a digest. Disabling a module leaves other programs’ settings intact.

| State | Meaning |
| --- | --- |
| `ready` | The program answered and its dependencies are ready. |
| `disabled` | The list switches this program off. |
| `missing` | Check the path, permissions, size and digest. |
| `unavailable` | Run `/usr/bin/python3 -ISB ~/mesh-sundial/active/mesh-sundial.pyz hello` yourself: an error of the program shows there alone. Then check the runtime, response format and timeout. |
| `module_too_old` | Update the module. |
| `host_too_old` | If `data_schema` in your reply is not 1, correct it. Otherwise update KOVAN. |
| `dependency_missing` | Resolve the remaining entries in `needs`. |

The result is a name-sorted array. An empty array means no registrations. A malformed entry such as an unreplaced digest makes the entire list unreadable (exit 1). Only `ready` has `usable: true`. Record health and contents remain unknown. See [JSON fields and reasons](json-api.md#modules---json).
