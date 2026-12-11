//! A blank statement.
// expect-at: 8:17
// expect-text: nmax::source: `statement` is empty

nmax::source!(
    blank,
    about = "github:tokio-rs/tokio",
    statement = "  ",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value."
    )],
);
