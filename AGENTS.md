# growstop: rules for agents

Read [README.md](README.md) first. The package is `evocaslab-growstop`, the command and the library `growstop`. Do not
publish to a registry and do not change the repo's visibility: those are the maintainer's decisions.

- Edit files with Edit/Write, not `cat >`, `sed -i` or Python heredocs through Bash.
- This repo follows its own rule: no scripts besides `scripts/release.sh`. New logic goes into the crate.
- Every rule has tests in `tests/it/`, on real git repositories. A change of what a rule refuses starts with a test and
  gets a `CHANGELOG.md` line: it is a behaviour change for every user.
- A question that cannot be answered is an error (exit code 2), never a pass.
- Every git call goes through the one helper in `src/git.rs`, which switches off commands named in the checkout's own
  git configuration.
- The `--json` output and `growstop agent-help` are a contract: a removed, renamed or retyped key bumps
  `SCHEMA_VERSION` and gets a `CHANGELOG.md` line; the page is `skills/growstop/references/agent-help.txt`.
- No network, no writes. Keep the dependency list short.
- Gate: `just q-check` (fmt, clippy with `-D warnings`, docs, tests, needs.yaml, zizmor, cargo-deny, `reuse lint`). The
  CI job `gate` runs the same recipe and is the required check on `main`.
- Checks run strict. Fix the code, do not silence the check; an exception carries its reason next to it.
- Commits are Conventional Commits. The README is updated in the same commit as a command, a key or an output changes.
- Licence: code `MIT OR Apache-2.0`, docs CC BY 4.0, the name and logo reserved (`TRADEMARKS.md`).

- Conformance: dev-flow
- Development flow: this repo follows HQ practices/dev-flow.md (kind: CLI tool; tiers T0 to T4); its path is the Atlas
  model `docs/architecture/dev-flow/`.
- T0 commit: the `prek` commit hooks. T1 push: `just q-check`, advisory. T2 landing: a pull request with the required
  check `gate`. T3 after merge: `ci.yml` on `main`. T4 nightly: `nightly.yml` (`just q-check` on `main`). A red T3 or
  T4 blocks a release tag, never a landing.
- Release: `just release <X.Y.Z> [push]` from a green `main` runs the gate, then tags; never tag by hand. It publishes
  nothing.
- A refusal at commit or landing is fixed at its cause on the branch, then run again. Never `--no-verify` or `SKIP=`,
  never a hand-written push to main; a weakened gate needs a `Gate-change:` line.
- WIP is committed and pushed to the work branch too. An unlanded or WIP branch merges `origin/main` first, then
  continues, and lands only by the dev flow.

## Recipes

| Prefix | Meaning |
| --- | --- |
| `q-` | quality: `q-fast` (the edit loop), `q-fmt`, `q-lint`, `q-test`, `q-needs`, `q-actions` (zizmor), `q-deny` (cargo-deny), `q-reuse`, `q-ommascan`, `q-check` (the gate) |
| `release` | `release <X.Y.Z> [push]`: the gate, then the annotated tag |

## Tasks live in HQ

This repo keeps no backlog files: its tasks live in the maintainer's backlog (`backlog_repo.source = hub`). The
`no-backlog-files` hook refuses an item file.
