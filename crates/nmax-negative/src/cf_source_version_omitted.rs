//! A source claim with no `version`.
// expect-at: 6:5
// expect-text: nmax::source: `version` is required

nmax::source!(
    no_version,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "tokio's source at one commit",
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value."
    )],
);
