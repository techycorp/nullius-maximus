//! Facts about Rust's panic machinery that `nmax::asserting` and the
//! runner rest on. Plain tests: judging them with nmax's own runner would
//! be circular.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

struct Marker(#[allow(dead_code)] Box<dyn Any + Send>);

/// Claim:    a payload passed to `resume_unwind` comes out of an outer
///           `catch_unwind` as the same type, inside another `catch_unwind`.
/// Fails if: unwinding re-boxed or replaced the payload (e.g. with a
///           `String` message), so `is::<Marker>()` on the payload is false.
/// Control:  a plain panic's payload is not a `Marker`.
#[test]
fn std_must_carry_a_resumed_payload_through_nested_catch_unwind() {
    let outer = catch_unwind(|| {
        let inner = catch_unwind(|| panic!("assertion failed"));
        let payload = inner.expect_err("the inner closure panicked");
        resume_unwind(Box::new(Marker(payload)))
    });
    let payload = outer.expect_err("the resumed panic reached the outer catch");
    assert!(payload.is::<Marker>(), "the payload is the Marker itself");
    assert!(
        !(&payload as &dyn Any).is::<Marker>(),
        "checking the Box, not its contents, would miss it"
    );

    let plain = catch_unwind(AssertUnwindSafe(|| panic!("not an assertion")));
    assert!(!plain.expect_err("panicked").is::<Marker>());
}

thread_local! {
    static HOOK_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Claim:    `resume_unwind` doesn't call the panic hook; `panic!` does.
///           nmax's quiet runs rest on it: `asserting` re-raises with
///           `resume_unwind`, so one assertion failure is one hook call,
///           and the location recorded is the assertion's.
/// Fails if: `resume_unwind` ran the hook, so the count after it is 1 and
///           the location recorded would be `asserting`'s.
/// Control:  a plain `panic!` on the same thread counts 1.
#[test]
fn std_must_not_call_the_panic_hook_on_resume_unwind() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        HOOK_CALLS.with(|c| c.set(c.get() + 1));
        previous(info);
    }));
    let calls = || HOOK_CALLS.with(std::cell::Cell::get);

    let resumed = catch_unwind(|| resume_unwind(Box::new(1u8)));
    assert!(resumed.is_err(), "resume_unwind unwinds");
    assert_eq!(calls(), 0, "resume_unwind called the hook");

    let plain = catch_unwind(|| panic!("a plain panic"));
    assert!(plain.is_err());
    assert_eq!(calls(), 1, "panic! called the hook once");
}
