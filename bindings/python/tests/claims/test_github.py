"""nmax's own source claim in Python (PY11's dogfood; TS's
bindings/node/ts/tests/claims/github.test.ts, Ruby's bindings/ruby/spec/claims/github_spec.rb and
the Rust suite's `github::oneshot_sender_doc`): the tokio `oneshot.rs` quotes, through the binding,
so a Python source claim fetches with the Rust claim's HTTP client, TLS stack, HTML text and
own-repo rule. nmax runs no tokio: the claim is an example of a code source claim, run as a consumer
runs one. `nmax_fast` (the URL rules, and git asked whether tokio is this repo) runs in the gate;
`nmax_real` fetches from GitHub in `just real`, under `nmax-real-guard`."""

import nmax

SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74"
ONESHOT = f"https://github.com/tokio-rs/tokio/blob/{SHA}/tokio/src/sync/oneshot.rs"

oneshot_sender_doc = nmax.source(
    "oneshot_sender_doc",
    about="github:tokio-rs/tokio",
    statement=(
        "a tokio oneshot Sender is the producer's handle, and send takes it by value, so it "
        "sends at most once"
    ),
    scope=(
        "tokio's source at one commit, quoted as an example of a code source claim; nmax runs "
        "no tokio"
    ),
    version=nmax.exact(SHA),
    sources=[
        {"url": ONESHOT, "quote": "The `Sender` handle is used by the producer to send the value."},
        {"url": ONESHOT, "quote": "pub fn send(mut self, t: T) -> Result<(), T> {"},
    ],
)
