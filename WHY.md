# Why growstop exists

Helper scripts grow. One more function goes into the script that is already there, the file passes any size anyone
planned, and it never becomes a tested tool in the project's main language. A limit on the length of a file does not
stop that: people trim lines to get under it, or start the next script beside it.

`growstop` looks at what a change adds, not at how long a file is. It refuses a new script that is really a tool, and
new logic in a script that is already past its limit. It lets through what should be easy: a small fix, a short call to
a compiled tool, and code that moves out into a file of its own.

It was built after three days in one repository in which no oversized file grew, as its size check demanded, while 277
new script files with 35,612 lines appeared next to them.

## When not to use it

- You only want a line limit per file: use [loq](https://github.com/jakekaplan/loq) or
  [sloc-guard](https://github.com/doraemonkeys/sloc-guard). Both are ready to install and do that job well.
- You want limits on functions, complexity or folder layout: use the linter of your language, or sloc-guard for folders.
- Scripts are the product of your repository. Then new logic in them is the work, not a problem.
- You need a released, stable tool: this one is experimental.

## Compared with

Checked on 2026-12-31.

This comes from each project's README and releases; the tools were not run.

| Tool | What it does better | What it does not do of this job | Pick it instead when | Checked on |
| --- | --- | --- | --- | --- |
| [loq](https://github.com/jakekaplan/loq) (Rust, MIT, 0.2.0) | Works with no configuration, token budgets for prompt files, `tighten` lowers the limits as files shrink, installs from PyPI and crates.io. | Counts the lines of a file, so logic swapped in at the same length passes, and a new script under the limit is fine. | a line limit is what you want | 2026-12-31 |
| [sloc-guard](https://github.com/doraemonkeys/sloc-guard) (Rust, Apache-2.0, 0.7.0) | Counts code lines per language, folder rules, `--suggest` names functions to split out, SARIF, HTML reports and trends. | The same: it limits the size of files and folders, not what a change adds to them. | you want size rules, reports and trends for a whole codebase | 2026-12-31 |
| [flake8-file-length](https://pypi.org/project/flake8-file-length/) | Runs inside flake8. | Python only, one limit for every file. | flake8 already runs and one limit is enough | 2026-12-31 |

## Why it works this way

- **The target branch is the baseline.** There is no file of recorded sizes to update, merge or raise by hand.
- **The configuration is read from the target branch.** A change that adds its own exception is still refused; the
  exception lands first, as a change of its own that somebody can judge. The one case is the change that adds the first
  `growstop.toml`: the target has none yet, so that file decides.
- **One number for a fix.** New lines are added up over the whole script, so cutting new logic into small functions does
  not hide it.
- **An unknown answer is not a pass.** No branch, a broken configuration or a failing git ends with exit code 2.

## What stays out

- **Auto-fixing.** What to split out is a design decision.
- **A parser per language.** Functions are found by their first line and their indentation or brace. That is enough to
  count new lines and keeps the tool to two script languages, Python and shell.
- **Style and complexity rules.** Linters have those.

## Sources

- <https://github.com/jakekaplan/loq>
- <https://github.com/doraemonkeys/sloc-guard>
- <https://pypi.org/project/flake8-file-length/>
