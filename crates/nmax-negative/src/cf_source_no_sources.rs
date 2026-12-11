//! An empty list of sources.
// expect-at: 11:15
// expect-text: nmax::source: a source claim needs at least one source

nmax::source!(
    none,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [],
);
