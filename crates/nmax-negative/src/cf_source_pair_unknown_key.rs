//! A source with an unknown key.
// expect-at: 14:9
// expect-text: nmax::source: unknown key in a source; expected url and quote

nmax::source!(
    pair_unknown_key,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value.",
        page = "x"
    )],
);
