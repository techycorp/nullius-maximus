//! A source without `quote`.
// expect-at: 12:9
// expect-text: nmax::source: a source needs `quote`

nmax::source!(
    pair_missing_quote,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [
        (url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs")
    ],
);
