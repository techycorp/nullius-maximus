//! An unknown top-level key.
// expect-at: 11:5
// expect-text: nmax::source: unknown key; expected about, statement, scope, version, depends_on or sources

nmax::source!(
    unknown_key,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value."
    )],
);
