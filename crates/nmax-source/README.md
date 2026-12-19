# nmax-source

Part of [nmax](https://github.com/techycorp/nullius-maximus), which checks what your tests believe about the hosted
services you can't run yourself, such as a payments API or a public data feed.

This crate is a source claim's checks, shared by the Rust wrapper and the bindings: the claim's own repo from git, the
URL and own-repo rules, and, with the `fetch` feature, each page fetched and each quote matched.

See the [repository](https://github.com/techycorp/nullius-maximus) for nmax's documentation. MIT licensed; the
third-party software it builds on is listed in `THIRD-PARTY-NOTICES`.
