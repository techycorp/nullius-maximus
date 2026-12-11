//! Async claim bodies (writer's call 7). `#[nmax::claim]` on an `async fn`
//! writes a sync adapter that boxes the body's future and hands it to
//! [`run_async`] with the interface's `block_on`. The run's record is
//! poll-scoped: it is this thread's record only while the body's own
//! future is polled, so a task the runtime polls between those polls (one
//! the body spawned, or one left over from an earlier run) finds no record.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use crate::clause::{Active, swap_record};

/// The consumer's `block_on`: runs a future to completion, polling it on
/// the calling thread, and lets a panic from it unwind out.
pub type BlockOn = for<'a> fn(Pin<Box<dyn Future<Output = ()> + 'a>>);

/// Runs an async claim body: `body` through `block_on`, with the run's
/// record set only while `body` is polled. What `#[nmax::claim]` writes for
/// an `async fn`; a hand-built [`crate::ClaimDecl`] calls it from its sync
/// `body`.
pub fn run_async(block_on: BlockOn, body: Pin<Box<dyn Future<Output = ()> + '_>>) {
    /// Puts the record back as this thread's once `block_on` is done, even
    /// if it unwinds.
    struct PutBack<'s>(&'s RefCell<Option<Active>>);
    impl Drop for PutBack<'_> {
        fn drop(&mut self) {
            swap_record(self.0.borrow_mut().take());
        }
    }
    let slot = RefCell::new(swap_record(None));
    let _put_back = PutBack(&slot);
    block_on(Box::pin(PollScoped { body, slot: &slot }));
}

/// The body's future, with the run's record held between its polls.
struct PollScoped<'a> {
    body: Pin<Box<dyn Future<Output = ()> + 'a>>,
    slot: &'a RefCell<Option<Active>>,
}

impl Future for PollScoped<'_> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        /// Takes the record back out of the thread, and puts back what was
        /// there, even if the poll unwinds.
        struct Out<'s> {
            slot: &'s RefCell<Option<Active>>,
            before: Option<Active>,
        }
        impl Drop for Out<'_> {
            fn drop(&mut self) {
                *self.slot.borrow_mut() = swap_record(self.before.take());
            }
        }
        let _out = Out {
            slot: self.slot,
            before: swap_record(self.slot.borrow_mut().take()),
        };
        self.body.as_mut().poll(cx)
    }
}
