# nmax-macros

Part of [nmax](https://github.com/techycorp/nullius-maximus), which checks what your tests believe about the systems you
don't own: an API, a CLI, a library, the OS.

This crate is the macros behind `#[nmax::claim]`, `#[nmax::stand_in]`, `#[nmax::perturbation]`, `nmax::source!` and
`nmax::assumption!`. Use them through the `nmax` crate, which re-exports them.

See the [repository](https://github.com/techycorp/nullius-maximus) for nmax's documentation. MIT licensed; the
third-party software it builds on is listed in `THIRD-PARTY-NOTICES`.
