//! A source URL pinned to a branch.
// expect-at: 12:15
// expect-text: nmax::source: source 1: a code URL must be pinned to a full 40-hex commit SHA

nmax::source!(
    branch,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/master/tokio/src/sync/oneshot.rs",
        quote = "x"
    )],
);
