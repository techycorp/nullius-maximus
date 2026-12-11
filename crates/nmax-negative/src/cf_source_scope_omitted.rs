//! A source claim with no `scope`.
// expect-at: 6:5
// expect-text: nmax::source: `scope` is required

nmax::source!(
    no_scope,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    version = exact("d64421a1fcd56d17b6a6347935246fbd22052b74"),
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value."
    )],
);
