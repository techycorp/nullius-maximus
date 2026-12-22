-- expect: Negative.CtorIdxBody.D.ctorIdx has @[implemented_by]
-- The gate's `ctorIdx` exception is for the `_impl` Lean generates. `D` is a
-- data type, and with one constructor its generated `ctorIdx` has no `_impl`,
-- so a hand-written one can be attached; only its body gives it away.
namespace Negative.CtorIdxBody

inductive D : Type where
  | mk

unsafe def D.ctorIdx._impl (_ : D) : Nat := 42

attribute [implemented_by D.ctorIdx._impl] D.ctorIdx

end Negative.CtorIdxBody
