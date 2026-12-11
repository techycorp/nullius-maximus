//! No `sources`.
// expect-at: 6:5
// expect-text: nmax::source: `sources` is required

nmax::source!(
    no_sources,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
);
