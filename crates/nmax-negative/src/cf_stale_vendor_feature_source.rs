//! A source claim in a consumer still enabling the `vendor` feature
//! (renamed `real`, Decision 35): a hard error.
// expect-at: 6:1
// expect-text: nmax: the `vendor` feature is now `real` (Decision 35)

nmax::source!(
    stale_source,
    about = "github:tokio-rs/tokio",
    statement = "a source claim with the old feature name",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value."
    )],
);
