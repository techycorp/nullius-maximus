//! A source without `url`.
// expect-at: 11:16
// expect-text: nmax::source: a source needs `url`

nmax::source!(
    pair_missing_url,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [(quote = "The `Sender` handle is used by the producer to send the value.")],
);
