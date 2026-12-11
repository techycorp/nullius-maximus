//! A quote empty after normalization, in the second source: every pair is checked.
// expect-at: 18:21
// expect-text: nmax::source: source 2: the quote is empty after normalization

nmax::source!(
    empty_quote,
    about = "github:tokio-rs/tokio",
    statement = "a Sender is the producer's handle",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [
        (
            url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
            quote = "The `Sender` handle is used by the producer to send the value."
        ),
        (
            url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
            quote = " \u{200B} "
        ),
    ],
);
