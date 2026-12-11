//! A fixture for spec/trusted/panic_claim_spec.rb: one export made as
//! bindings/ruby/ext/nmax's are (magnus's `function!`, `define_module_function`),
//! which panics with its argument.

use magnus::{Error, Ruby, function};

fn panic_with(message: String) -> String {
    panic!("{message}")
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    ruby.define_module("NmaxPanicProbe")?
        .define_module_function("panic_with", function!(panic_with, 1))?;
    Ok(())
}
