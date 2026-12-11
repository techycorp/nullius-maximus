-- expect: Negative.CtorIdxAbuse.P.ctorIdx has @[implemented_by]
namespace Negative.CtorIdxAbuse

inductive P : Prop where
  | mk

unsafe def P.ctorIdx._impl (_ : P) : Nat := 42

@[implemented_by P.ctorIdx._impl]
def P.ctorIdx (_ : P) : Nat := 41

end Negative.CtorIdxAbuse
