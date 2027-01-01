# Quality: format, lint, tests, dependencies. `q-check` is the gate.

# Format the code.
[group('quality')]
q-fmt:
    cargo fmt --all

# Check the format, clippy (warnings are errors) and the API docs.
[group('quality')]
q-lint:
    cargo fmt --all --check
    cargo clippy --all-targets --locked -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked

# Run the tests.
[group('quality')]
q-test:
    cargo test --locked

# The edit loop: format, clippy, tests.
[group('quality')]
q-fast: q-fmt
    cargo clippy --all-targets --locked -- -D warnings
    cargo test --locked

# needs.yaml is valid and the README needs table is current.
[group('quality')]
q-needs:
    uvx --from evocaslab-needs==0.2.0 needs lint
    uvx --from evocaslab-needs==0.2.0 needs render --check

# Audit the GitHub workflows and dependabot.yml with zizmor (offline audits unless GH_TOKEN is set).
[group('quality')]
q-actions:
    uvx zizmor@1.32.0 .github

# Licences, advisories, bans and sources of the dependencies (cargo-deny, deny.toml).
[group('quality')]
q-deny:
    cargo deny --locked check

# Every file has a licence and a copyright holder (REUSE.toml).
[group('quality')]
q-reuse:
    uvx reuse@6.2.0 lint

# Ommascan public-profile scan; needs `ommascan` on PATH and OMMASCAN_RULES (findings: fix, or record in ommascan.toml)
[group('quality')]
q-ommascan:
    ommascan scan static . --rules "${OMMASCAN_RULES:?set OMMASCAN_RULES to the ommascan rules directory}" --preset public --format result

# The gate.
[group('quality')]
q-check: q-lint q-test q-needs q-actions q-deny q-reuse
