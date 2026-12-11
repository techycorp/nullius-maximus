import Lean

/-!
The gate's rules, as pure functions over a loaded environment. `GateMain`
runs them on the compiled modules, loaded as data, so nothing a checked
module defines (an elaborator, a command) runs during the check.

A declaration fails the gate if:

* it depends on an axiom beyond Lean's standard three, which catches
  `sorry` (`sorryAx`), user `axiom`s and `native_decide`;
* it is `unsafe` or `opaque` (`partial def` compiles to these), or has
  `@[extern]` or `@[implemented_by]`, any of which lets compiled code differ
  from the definition proofs see.

* the checked modules load any module outside Lean's `Init` and the
  checked prefix. Only `Init` is trusted without checking, so no
  declaration can come from an unchecked module (one built with the kernel
  check skipped, say), and no metaprogramming library is in reach.

Every declaration counts, including `private` and compiler-generated ones.
The one exception is the `ctorIdx` function Lean generates for a data
(non-`Prop`) inductive type, recognized by its generated shape. Whether the
kernel checked each declaration is a separate check (`leanchecker`).
-/

namespace Nullius.Gate

open Lean

/-- The axioms a proof may use. -/
def allowedAxioms : List Name := [``propext, ``Classical.choice, ``Quot.sound]

/-- Whether a module belongs to the checked project. -/
def ownModule (pre : Name) (m : Name) : Bool := pre.isPrefixOf m

/-- The constants declared in modules under `pre`. -/
def ownConstants (env : Environment) (pre : Name) : Array (Name × ConstantInfo) :=
  env.constants.fold (init := #[]) fun acc n ci =>
    match env.getModuleIdxFor? n with
    | some idx =>
      match env.header.moduleNames[idx.toNat]? with
      | some m => if ownModule pre m then acc.push (n, ci) else acc
      | none => acc
    | none => acc

/-- The constants an expression mentions. -/
def usedConstants (ci : ConstantInfo) : Array Name :=
  let fromValue := match ci.value? (allowOpaque := true) with
    | some v => v.getUsedConstants
    | none => #[]
  ci.type.getUsedConstants ++ fromValue

/-- Every axiom a constant depends on, transitively. -/
partial def axiomsOf (env : Environment) (start : Name) : Array Name := Id.run do
  let mut seen : NameSet := {}
  let mut stack : Array Name := #[start]
  let mut found : Array Name := #[]
  while !stack.isEmpty do
    let n := stack.back!
    stack := stack.pop
    if seen.contains n then continue
    seen := seen.insert n
    match env.find? n with
    | some (.axiomInfo _) => found := found.push n
    | some ci => stack := stack ++ usedConstants ci
    | none => pure ()
  return found

/-- The final codomain of a type, after all its binders. -/
partial def resultSort : Expr → Expr
  | .forallE _ _ b _ => resultSort b
  | e => e

/-- A data inductive type `p` (its type does not end in `Prop`). -/
def isDataInductive (env : Environment) (p : Name) : Bool :=
  match env.find? p with
  | some (.inductInfo i) => resultSort i.type != .sort .zero
  | _ => false

/-- Lean's generated `I.ctorIdx._impl` mentions only the type `I` and
`getObjTagNat` (it reads the constructor tag). Observed in Lean 4.36.0. -/
def isGeneratedCtorIdxImpl (env : Environment) (p n : Name) : Bool :=
  match env.find? n with
  | some ci =>
    match ci.value? (allowOpaque := true) with
    | some v => v.getUsedConstants.all fun c => c == `getObjTagNat || c == p
    | none => false
  | none => false

/-- The generated `ctorIdx` of a data inductive type, and its `_impl`. -/
def generatedCtorIdx (env : Environment) (n : Name) : Bool :=
  match n with
  | .str (.str p "ctorIdx") "_impl" =>
    isDataInductive env p && isGeneratedCtorIdxImpl env p n
  | .str p "ctorIdx" =>
    isDataInductive env p &&
      Compiler.getImplementedBy? env n == some (n.str "_impl") &&
      isGeneratedCtorIdxImpl env p (n.str "_impl")
  | _ => false

/-- Why a declaration's compiled code may differ from its definition. -/
def compiledDiffers (env : Environment) (n : Name) (ci : ConstantInfo) :
    Option String :=
  if generatedCtorIdx env n then none
  else if ci.isUnsafe then some "is unsafe"
  else if ci matches .opaqueInfo _ then some "is opaque"
  else if isExtern env n then some "has @[extern]"
  else if (Compiler.getImplementedBy? env n).isSome then
    some "has @[implemented_by]"
  else none

/-- Loaded modules outside `Init` and the prefix `pre`. -/
def foreignModules (env : Environment) (pre : Name) : Array Name :=
  env.header.moduleNames.filter fun m => !(Name.isPrefixOf `Init m || ownModule pre m)

/-- Every violation among the constants of modules under `pre`. -/
def violations (env : Environment) (pre : Name) : Array String × Nat :=
  let own := ownConstants env pre
  let foreign := (foreignModules env pre).map fun m =>
    s!"{m} is loaded, but only Init and {pre} may be"
  let bad := own.foldl (init := foreign) fun acc (n, ci) =>
    let acc := match compiledDiffers env n ci with
      | some why => acc.push s!"{n} {why}"
      | none => acc
    (axiomsOf env n).foldl (init := acc) fun acc a =>
      if allowedAxioms.contains a then acc else acc.push s!"{n} uses {a}"
  (bad, own.size)

end Nullius.Gate
