# Changelog

## Unreleased

- `new-kept` no longer refuses a change to a short script that a timer already ran on the target branch.
- `new-logic` no longer charges a moved function because a rewritten one used up its lines first.
- `new-kept` counts `a_test.py`, `a_tests.py` and `a.test.py` as tests of `a.py`, not only `test_a.py`.
- `growstop check` resolves `--root` to the repository top-level, so running from a subdirectory checks the repository
  instead of skipping changed files.
- `growstop check` fails with an error when the checkout configures a git filter whose name contains `=`, or when a
  checkout file cannot be read.
- `new-logic` no longer treats `name() (` as an unclosed shell function that swallows following functions.

## 0.1.0 - 2027-01-01

- `growstop check`: the rules `new-kept`, `new-logic` and `size`, configured by `growstop.toml`, with text and `--json`
  output.
- `growstop agent-help`: the contract for AI agents and scripts.
