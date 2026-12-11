//! `clauses` on a source claim.
// expect-at: 8:5
// expect-text: nmax::source: a source claim has one clause, its `statement`; `clauses` is for tested claims

nmax::source!(
    source_clauses,
    about = "github:tokio-rs/tokio",
    clauses = [SENDER = "a Sender is the producer's handle"],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value."
    )],
);
