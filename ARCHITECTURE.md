# Architecture

Not yet reviewed.

`growstop` is one command-line program without state. It asks git what a change contains, applies three rules to it and
prints the refusals. Developers, commit hooks and CI run it.

## Context

```mermaid
flowchart LR
    accTitle: Context
    accDescr: A developer, a commit hook or CI runs growstop, which reads the checkout and its history through git.
    user(["Developer, hook or CI [person]"]) -->|"runs [CLI]"| tool["growstop [Rust]"]
    tool -->|"reads [git process, files]"| repo[("Checkout [git repository]")]
    classDef person fill:#F2E6ED,stroke:#A8558A,stroke-width:2px,color:#1B1F24
    classDef service fill:#D9EAF3,stroke:#0072B2,stroke-width:2px,color:#1B1F24
    classDef store fill:#E0ECE0,stroke:#2E7D32,stroke-width:2px,color:#1B1F24
    class user person
    class tool service
    class repo store
```

## Containers

```mermaid
flowchart TB
    accTitle: Containers
    accDescr: One program runs per check. It starts git processes and reads the configuration and the tracked files.
    subgraph host["Developer machine or CI runner"]
        cli["growstop [Rust binary]<br/>one run per check"] -->|"starts [process]"| git["git [external program]"]
        git -->|"reads [objects]"| repo[("Checkout [git repository]")]
        cli -->|"reads [files]"| repo
    end
    classDef service fill:#D9EAF3,stroke:#0072B2,stroke-width:2px,color:#1B1F24
    classDef external fill:#E9E9E9,stroke:#6E6E6E,stroke-width:2px,color:#1B1F24,stroke-dasharray:5 3
    classDef store fill:#E0ECE0,stroke:#2E7D32,stroke-width:2px,color:#1B1F24
    class cli service
    class git external
    class repo store
```

## Codemap

- `src/main.rs`: the command line, the two output formats and the exit codes. No rule lives here.
- `src/rules.rs`: the three rules and the order they run in; the entry point `check`.
- `src/logic.rs`: how many lines of new logic one text has over another. Pure, knows neither git nor paths.
- `src/kept.rs`: what a script is and why it counts as a kept tool.
- `src/git.rs`: every call of git and every read of the checkout.
- `src/config.rs`: `growstop.toml`, its defaults and its checks.

## Invariants

- A question that cannot be answered is an error, never a pass (`no_answer_is_not_a_pass`).
- The configuration comes from the target branch when it has one (`a_change_cannot_excuse_itself`).
- What a merge of the target brings in is never held against the change (`what_a_merge_of_the_target_brings_is_not_ours`).
- The checkout's git configuration cannot start a command (`a_hostile_checkout_runs_nothing`).
- Only `src/git.rs` starts a program or reads a file (`only_git_rs_starts_programs_and_reads_files`), and nothing uses
  the network (`nothing_uses_the_network`).
- The tool writes nothing. No test proves this one.
