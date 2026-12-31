# Contributing

`growstop` is a small project with one maintainer: there is no support contract, and a closed issue is not a verdict on
you. Forks are welcome.

## Set up and check

```bash
just q-check   # fmt, clippy, docs, tests, needs.yaml, zizmor, cargo-deny, licences
```

It needs [rustup](https://rustup.rs), [just](https://just.systems), [uv](https://docs.astral.sh/uv/) and
`cargo install --locked cargo-deny`. CI runs the same recipe on every pull request.

## A change

1. Open an issue before a large change, so we agree on the direction.
2. A change of what is refused starts with a test in `tests/it/`.
3. Every commit of an outside contribution carries a `Signed-off-by` line (`git commit --signoff`): with it you certify
   the [Developer Certificate of Origin 1.1](https://developercertificate.org/). There is no contributor agreement. Say
   in the pull request if an AI tool wrote part of the change; you must be able to explain all of it.

Unless you say otherwise, a contribution is licensed as the project is: code `MIT OR Apache-2.0`, documentation
CC BY 4.0. A vulnerability goes through [SECURITY.md](SECURITY.md), not an issue.
