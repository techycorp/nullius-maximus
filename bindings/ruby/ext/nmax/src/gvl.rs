//! Calling Rust with the GVL released (writer's call 9; outpunch's
//! `bindings/ruby/ext/outpunch/src/gvl.rs` at 38967aa: `Call`, `call`,
//! `trampoline`, `unblock_with` and `call_without_gvl`, copied; its
//! tokio-based `without_gvl` isn't, since nmax has no tokio). Only
//! `source_real` (and the test bundle's `source_real_local`) releases the
//! GVL: every other call holds it, `source_fast` while it runs git (the
//! own-repo rule) too, so the consumer's other threads wait on that git
//! call; the rest are CPU-only. A panic in `func` is
//! caught on the releasing thread and resumed on the Ruby thread, so nothing
//! unwinds through Ruby's C frames.

use std::ffi::c_void;
use std::panic::{self, AssertUnwindSafe};

struct Call<F, R> {
    func: Option<F>,
    result: Option<std::thread::Result<R>>,
}

unsafe extern "C" fn call<F: FnOnce() -> R, R>(data: *mut c_void) -> *mut c_void {
    let call = unsafe { &mut *(data as *mut Call<F, R>) };
    if let Some(func) = call.func.take() {
        call.result = Some(panic::catch_unwind(AssertUnwindSafe(func)));
    }
    std::ptr::null_mut()
}

fn trampoline<F: FnOnce() -> R, R>(
    _: &Call<F, R>,
) -> unsafe extern "C" fn(*mut c_void) -> *mut c_void {
    call::<F, R>
}

unsafe extern "C" fn unblock_with<U: Fn() + Sync>(data: *mut c_void) {
    let unblock = unsafe { &*(data as *const U) };
    unblock();
}

/// Runs `func` once with the GVL released; `unblock` is called (from
/// another thread) when Ruby interrupts this one, and must make `func`
/// return soon. Returns `None` when Ruby did not call `func` because an
/// interrupt was already pending; the caller handles interrupts
/// (`Ruby::thread_check_ints`) and retries.
pub fn call_without_gvl<F, R, U>(func: F, unblock: &U) -> Option<R>
where
    F: FnOnce() -> R,
    U: Fn() + Sync,
{
    let mut state = Call {
        func: Some(func),
        result: None,
    };
    unsafe {
        rb_sys::rb_thread_call_without_gvl2(
            Some(trampoline(&state)),
            &mut state as *mut _ as *mut c_void,
            Some(unblock_with::<U>),
            unblock as *const U as *mut c_void,
        );
    }
    match state.result {
        Some(Ok(value)) => Some(value),
        Some(Err(payload)) => panic::resume_unwind(payload),
        None => None,
    }
}
