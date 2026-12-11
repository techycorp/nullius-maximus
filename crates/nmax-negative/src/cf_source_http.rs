//! An http source URL.
// expect-at: 11:23
// expect-text: nmax::source: source 1: a source URL must be https

nmax::source!(
    http,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [(url = "http://example.com/docs", quote = "x")],
);
