---
name: growstop
description: Check that a change adds no new logic to oversized scripts and no new script that is really a tool. Use before committing or landing a change to Python or shell files, or when growstop refused one.
license: MIT
---

# growstop

This skill runs no scripts of its own and downloads nothing. It tells an agent how to call the installed tool and read
its answer.

## Run it

```bash
growstop check --base origin/main --json
```

`--root` names another checkout. The tool reads tracked files only: `git add` a new one first.

`growstop agent-help` prints the contract of the installed version: commands, exit codes and the JSON.

## Read the result

The document has `schema_version` 1; stop and tell the user about a number you do not know.
Exit code 0: nothing refused. 1: `findings` holds one entry per refusal (`path`, `rule`, `why`) and `advice` says what
this repository wants instead. 2: the check could not be done; that is not a pass.

## What to do about a refusal

- `new-kept`: write the tool in the project's main language. Do not shorten it to 49 lines.
- `new-logic`: put the new logic into the main language and call it, or move a separate job out of the script.
- `size`: move a part out of the file.

Do not edit `growstop.toml` in the same change: the version on the target branch decides
(the checkout's file only while the target has none). When a script really has to
be one, propose the exception with its reason as a change of its own.
