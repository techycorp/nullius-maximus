# nmax-fetch

Part of [nmax](https://github.com/techycorp/nullius-maximus), which checks what your tests believe about the hosted
services you can't run yourself, such as a payments API or a public data feed.

This crate is the HTTP side of a source claim's quote check: each page fetched once, failures kept, with the core
deciding which responses count.

See the [repository](https://github.com/techycorp/nullius-maximus) for nmax's documentation. MIT licensed; the
third-party software it builds on is listed in `THIRD-PARTY-NOTICES`.
