---
id: D-261231-target-branch-is-the-baseline
date: 2026-12-31
status: accepted
---

# The target branch is the baseline

## Context

A check that lets old files stay large needs to know how large they were. The usual answer is a file with the recorded
sizes. That file conflicts when two branches touch it, goes stale, and can be raised in the change it should stop.

## Considered options

| Option | For | Against |
| --- | --- | --- |
| A committed file of sizes | works without history | conflicts, goes stale, can be raised in the change it should stop |
| A fixed limit with no memory | nothing to compare | every old long file blocks every change |
| Git as the memory (chosen) | nothing to maintain | needs the target branch in the clone |

## Decision

`growstop` keeps no such file. It compares a change with its merge base and the tip of the branch it lands on, and it
reads its configuration, exceptions included, from that tip.

## Consequences

- Nothing to update, merge or raise. An exception has to land before the change that needs it.
- The tool needs the history: a shallow clone without the target branch ends with exit code 2.
