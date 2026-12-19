# nmax

Part of [nmax](https://github.com/techycorp/nullius-maximus), which checks what your tests believe about the hosted
services you can't run yourself, such as a payments API or a public data feed.

This crate is the Rust library. You declare each fact your tests rely on about an outside system as a claim in test
code; nmax runs the claim's test against its stand-ins and the real system and judges the evidence.

See the [repository](https://github.com/techycorp/nullius-maximus) for nmax's documentation. MIT licensed; the
third-party software it builds on is listed in `THIRD-PARTY-NOTICES`.
