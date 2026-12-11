//! A source claim with no `about`, `scope` or `version`: one error names
//! them all.
// expect-at: 7:5
// expect-text: nmax::source: `about`, `scope` and `version` are required: `about = "…"`

nmax::source!(
    no_keys,
    statement = "a Sender is the producer's handle",
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value."
    )],
);
