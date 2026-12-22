-- expect: Negative.CtorIdxAbuse.P.ctorIdx has @[implemented_by]
-- The gate's `ctorIdx` exception is for data types. `P` is a `Prop`, for
-- which Lean generates no `ctorIdx`; `_impl` has the generated one's body, so
-- only `P`'s sort gives it away.
namespace Negative.CtorIdxAbuse

inductive P : Prop where
  | mk

unsafe def P.ctorIdx._impl (p : P) : Nat := getObjTagNat p

@[implemented_by P.ctorIdx._impl]
def P.ctorIdx (_ : P) : Nat := 41

end Negative.CtorIdxAbuse
