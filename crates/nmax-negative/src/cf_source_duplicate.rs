//! One pair given twice, written as the blob and the raw URL.
// expect-at: 17:19
// expect-text: nmax::source: source 2 repeats source 1 (same page, same quote)

nmax::source!(
    twice,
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
            url = "https://raw.githubusercontent.com/tokio-rs/tokio/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
            quote = "The `Sender` handle is used by the producer to send the value."
        ),
    ],
);
