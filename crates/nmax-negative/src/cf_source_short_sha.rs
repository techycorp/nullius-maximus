//! A source URL pinned to a short SHA.
// expect-at: 12:15
// expect-text: nmax::source: source 1: a code URL must be pinned to a full 40-hex commit SHA

nmax::source!(
    short,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1/tokio/src/sync/oneshot.rs",
        quote = "x"
    )],
);
