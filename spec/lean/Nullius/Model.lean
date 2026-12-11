/-!
# The object model and its rules (M1)

The claim model of Decision 23 (the archive's redesign notes) and its
well-formedness rules, in two forms written independently:

* `Violates m e`: what each error means, stated over list membership (the
  specification);
* `validate m`: the checker, per object, in the shape the Rust core uses
  (the implementation).

Theorem 1 (`mem_allErrs`): an error is reported exactly when it holds.
Theorem 2 (`live_*`): every rule can be broken alone. The derived theorems
check that the rules say what the decisions say in prose, and `base_wf`
that every shape the decisions allow is well formed. `just spec` also runs
the mutants in `spec/lean/mutants.txt`: each breaks a named theorem.

IDs are type parameters: claim IDs `C`, world IDs `F`, `about` values `A`,
clause IDs `K` (Decision 37: a claim is one or more clauses, some needing
others; its wrong worlds are stand-ins listed in `failsIf` and perturbations
listed in `perturbs`, each under one clause; the wrapper gives each claim
today one implicit clause, `statement`, and no `needs` or perturbations).
Duplicate entries in `faithful`, `failsIf` and `perturbs` are allowed and
ignored. An

unreachable stand-in for an `about` with no tested claim, and a stand-in with no links, are
allowed (writer's decisions: harmless, and nothing in the decisions forbids
them).
-/

namespace Nullius.Model

/-- A claim's evidence (Decisions 23 and 27). `control = none` is the
explicit none; `faithful` names the stand-ins the test must pass against, and
may be empty (Q52 b); `failsIf` names each wrong-world stand-in with the clause
whose assertion it must fail, and `perturbs` each perturbation with its
clause (Decision 37). -/
inductive Evidence (C F K : Type) where
  | verifiedTest (control : Option C) (faithful : List F) (failsIf : List (K × F))
      (perturbs : List (K × F))
  | unverifiedSource
  deriving DecidableEq, Repr

/-- A claim. `statement` and the clauses' texts are human text with no
rule, so they are left out; `clauses` are the clauses' IDs. `needs` lists
`(j, k)` when clause `j` needs clause `k` (writer's call 3 of the clause
plan): `j` is exempt from isolation in `k`'s wrong worlds, and only there
(direct, not transitive). -/
structure Claim (C F A K : Type) where
  id : C
  about : A
  clauses : List K
  needs : List (K × K)
  evidence : Evidence C F K
  deriving DecidableEq, Repr

/-- A stand-in: its `about`. Its links are on the claims (Decision 27). -/
structure WorldDecl (C F A : Type) where
  id : F
  about : A
  deriving DecidableEq, Repr

/-- Claims, stand-ins, perturbations, and the `about`s that have an unreachable stand-in
(Decision 24; one per `about` is the writer's reading of "one per vendor
interface"). An unreachable stand-in is not a stand-in. A perturbation (Decision 37) is a
wrong world made from the real value in the real tier; it has a stand-in's
shape and shares the stand-ins' ID space (writer's call 6). -/
structure Model (C F A K : Type) where
  claims : List (Claim C F A K)
  standIns : List (WorldDecl C F A)
  perturbations : List (WorldDecl C F A)
  unreachable : List A
  deriving DecidableEq, Repr

section Defs

variable {C F A K : Type}

/-- A `verified.test` claim. -/
def Claim.isTest (c : Claim C F A K) : Bool :=
  match c.evidence with
  | .verifiedTest .. => true
  | .unverifiedSource => false

/-- A tested claim's control, or none (also none for a source claim). -/
def Claim.control? (c : Claim C F A K) : Option C :=
  match c.evidence with
  | .verifiedTest k _ _ _ => k
  | .unverifiedSource => none

/-- A tested claim's faithful stand-ins (empty for a source claim). -/
def Claim.faithful (c : Claim C F A K) : List F :=
  match c.evidence with
  | .verifiedTest _ fs _ _ => fs
  | .unverifiedSource => []

/-- A tested claim's wrong-world stand-ins, each with its clause (empty for a
source claim). -/
def Claim.failsIf (c : Claim C F A K) : List (K × F) :=
  match c.evidence with
  | .verifiedTest _ _ fs _ => fs
  | .unverifiedSource => []

/-- A tested claim's perturbations, each with its clause (empty for a
source claim). -/
def Claim.perturbs (c : Claim C F A K) : List (K × F) :=
  match c.evidence with
  | .verifiedTest _ _ _ qs => qs
  | .unverifiedSource => []

/-- `j` reaches `k` through `needs` in at least one and at most `s` steps:
the spec. -/
def Reaches (n : List (K × K)) : Nat → K → K → Prop
  | 0, _, _ => False
  | s + 1, j, k => ∃ p ∈ n, p.1 = j ∧ (p.2 = k ∨ Reaches n s p.2 k)

/-- `Reaches`, the checker. -/
def reachB [DecidableEq K] (n : List (K × K)) : Nat → K → K → Bool
  | 0, _, _ => false
  | s + 1, j, k => n.any fun p => p.1 == j && (p.2 == k || reachB n s p.2 k)

theorem reachB_iff [DecidableEq K] (n : List (K × K)) (s : Nat) (j k : K) :
    reachB n s j k = true ↔ Reaches n s j k := by
  induction s generalizing j with
  | zero => simp [reachB, Reaches]
  | succ s ih => simp [reachB, Reaches, ih]

instance [DecidableEq K] (n : List (K × K)) (s : Nat) (j k : K) :
    Decidable (Reaches n s j k) :=
  decidable_of_iff _ (reachB_iff n s j k)

end Defs

/-- `Reaches` starts at the needing side of some entry. -/
theorem Reaches.needer {K : Type} {n : List (K × K)} {s : Nat} {j k : K}
    (h : Reaches n s j k) : ∃ x, (j, x) ∈ n := by
  cases s with
  | zero => exact absurd h id
  | succ s => obtain ⟨⟨a, b⟩, hp, rfl, -⟩ := h; exact ⟨b, hp⟩


/-- The rules, one per independent condition (rules 1, 4 and 7 of the plan
split in parts). Rule 5, "a tested claim names a faithful stand-in", was
removed by Q52 b, and rule 4a, "a tested claim names a wrong-world stand-in",
was replaced by rule 14 (Decision 37); their labels are not reused. -/
inductive Rule where
  | dupClaim | dupWorld | dupUnreachable
  | badControl | controlHasControl | controlAbout
  | clauseNoWrongWorld | missingStandIn
  | noClauses | undeclaredClause
  | dupClause | needsCycle | sharedWrongWorld
  | missingPerturbation | aboutViaPerturb
  | missingFaithful
  | aboutViaFaithful | aboutViaFailsIf
  | bothRoles | controlNotFaithful | noUnreachable
  deriving DecidableEq, Repr

/-- An error, with the IDs at fault. -/
inductive Err (C F A K : Type) where
  /-- 1a: two claims share this ID. -/
  | dupClaim (c : C)
  /-- 1b: two stand-ins or perturbations share this ID (one ID space,
  writer's call 6). -/
  | dupWorld (f : F)
  /-- 1c: two unreachable stand-ins for this `about`. -/
  | dupUnreachable (a : A)
  /-- 2: claim `c`'s control `k` is not an existing tested claim other than
  `c`. -/
  | badControl (c k : C)
  /-- 3: claim `c`'s control `k` has a control of its own (Decision 23). -/
  | controlHasControl (c k : C)
  /-- 11: claim `c`'s control `k` is a claim with another `about` (Decision
  23; implied by rules 7a and 9 only while a faithful stand-in was required). -/
  | controlAbout (c k : C)
  /-- 14: clause `k` of tested claim `c` has no wrong world: no wrong-world
  stand-in and no perturbation listed under it (Decisions 13 and 37; replaces
  rule 4a). -/
  | clauseNoWrongWorld (c : C) (k : K)
  /-- 4b: claim `c`'s `failsIf` names `f`, which is no stand-in (Decision 13). -/
  | missingStandIn (c : C) (f : F)
  /-- 12: claim `c` has no clauses, tested or source (Decision 37: without
  this rule "every clause passes" holds of nothing). -/
  | noClauses (c : C)
  /-- 13: claim `c` names clause `k`, which it doesn't declare, as a key of
  its `failsIf` or `perturbs`, or on either side of its `needs` (Decision
  37). -/
  | undeclaredClause (c : C) (k : K)
  /-- 15: claim `c` declares clause `k` twice. -/
  | dupClause (c : C) (k : K)
  /-- 16: clause `k` of claim `c` needs itself, directly or through other
  clauses (writer's call 3: with mutual needs one world breaking everything
  is green on both clauses). -/
  | needsCycle (c : C) (k : K)
  /-- 17: claim `c` lists the wrong world `f` (a stand-in or a perturbation)
  under two clauses (writer's call 3). -/
  | sharedWrongWorld (c : C) (f : F)
  /-- 18: claim `c`'s `perturbs` names `f`, which is no perturbation. -/
  | missingPerturbation (c : C) (f : F)
  /-- 19: claim `c` names perturbation `f` in `perturbs`, with another
  `about` (Decision 18's rule for stand-ins, applied to perturbations). -/
  | aboutViaPerturb (c : C) (f : F)
  /-- 6: claim `c`'s `faithful` names `f`, which is no stand-in (Decision 27). -/
  | missingFaithful (c : C) (f : F)
  /-- 7a: claim `c` names stand-in `f` in `faithful`, with another `about`
  (Decision 18). -/
  | aboutViaFaithful (c : C) (f : F)
  /-- 7b: claim `c` names stand-in `f` in `failsIf`, with another `about`
  (Decision 18; this direction is the writer's reading of "linked"). -/
  | aboutViaFailsIf (c : C) (f : F)
  /-- 8: claim `c` names stand-in `f` in both `faithful` and `failsIf` (Q36). -/
  | bothRoles (f : F) (c : C)
  /-- 9: claim `c` names stand-in `f` in `faithful`, and its control `k` doesn't
  (Decision 23). -/
  | controlNotFaithful (f : F) (c k : C)
  /-- 10: a tested claim is about `a`, which has no unreachable stand-in (Decision 24). -/
  | noUnreachable (a : A)
  deriving DecidableEq, Repr

/-- The rule an error breaks. -/
def Err.rule {C F A K : Type} : Err C F A K → Rule
  | .dupClaim .. => .dupClaim
  | .dupWorld .. => .dupWorld
  | .dupUnreachable .. => .dupUnreachable
  | .badControl .. => .badControl
  | .controlHasControl .. => .controlHasControl
  | .controlAbout .. => .controlAbout
  | .clauseNoWrongWorld .. => .clauseNoWrongWorld
  | .missingStandIn .. => .missingStandIn
  | .noClauses .. => .noClauses
  | .undeclaredClause .. => .undeclaredClause
  | .dupClause .. => .dupClause
  | .needsCycle .. => .needsCycle
  | .sharedWrongWorld .. => .sharedWrongWorld
  | .missingPerturbation .. => .missingPerturbation
  | .aboutViaPerturb .. => .aboutViaPerturb
  | .missingFaithful .. => .missingFaithful
  | .aboutViaFaithful .. => .aboutViaFaithful
  | .aboutViaFailsIf .. => .aboutViaFailsIf
  | .bothRoles .. => .bothRoles
  | .controlNotFaithful .. => .controlNotFaithful
  | .noUnreachable .. => .noUnreachable

section Spec

variable {C F A K : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K]

/-- What each error means: the specification, over list membership. Every
claim or stand-in with a given ID counts, so the rules mean the same with
duplicate IDs. A cycle is one within as many steps as the claim has
clauses (a cycle through declared clauses has a simple one that short). -/
def Violates (m : Model C F A K) : Err C F A K → Prop
  | .dupClaim i => 2 ≤ (m.claims.map (·.id)).count i
  | .dupWorld i => 2 ≤ ((m.standIns ++ m.perturbations).map (·.id)).count i
  | .dupUnreachable a => 2 ≤ m.unreachable.count a
  | .badControl i k => ∃ c ∈ m.claims, c.id = i ∧ c.control? = some k ∧
      (k = i ∨ ¬ ∃ d ∈ m.claims, d.id = k ∧ d.isTest = true)
  | .controlHasControl i k => ∃ c ∈ m.claims, c.id = i ∧ c.control? = some k ∧
      ∃ d ∈ m.claims, d.id = k ∧ d.control? ≠ none
  | .controlAbout i k => ∃ c ∈ m.claims, c.id = i ∧ c.control? = some k ∧
      ∃ d ∈ m.claims, d.id = k ∧ d.about ≠ c.about
  | .clauseNoWrongWorld i k => ∃ c ∈ m.claims, c.id = i ∧ c.isTest = true ∧ k ∈ c.clauses ∧
      (¬ ∃ p ∈ c.failsIf, p.1 = k) ∧ ¬ ∃ p ∈ c.perturbs, p.1 = k
  | .missingStandIn i g => ∃ c ∈ m.claims, c.id = i ∧ (∃ p ∈ c.failsIf, p.2 = g) ∧
      ¬ ∃ f ∈ m.standIns, f.id = g
  | .noClauses i => ∃ c ∈ m.claims, c.id = i ∧ c.clauses = []
  | .undeclaredClause i k => ∃ c ∈ m.claims, c.id = i ∧
      ((∃ p ∈ c.failsIf, p.1 = k) ∨ (∃ p ∈ c.perturbs, p.1 = k) ∨
        (∃ p ∈ c.needs, p.1 = k) ∨ (∃ p ∈ c.needs, p.2 = k)) ∧
      k ∉ c.clauses
  | .dupClause i k => ∃ c ∈ m.claims, c.id = i ∧ 2 ≤ c.clauses.count k
  | .needsCycle i k => ∃ c ∈ m.claims, c.id = i ∧ Reaches c.needs c.clauses.length k k
  | .sharedWrongWorld i g => ∃ c ∈ m.claims, c.id = i ∧
      ∃ p ∈ c.failsIf ++ c.perturbs, p.2 = g ∧
        ∃ q ∈ c.failsIf ++ c.perturbs, q.2 = g ∧ q.1 ≠ p.1
  | .missingPerturbation i g => ∃ c ∈ m.claims, c.id = i ∧ (∃ p ∈ c.perturbs, p.2 = g) ∧
      ¬ ∃ f ∈ m.perturbations, f.id = g
  | .aboutViaPerturb i g => ∃ c ∈ m.claims, c.id = i ∧ (∃ p ∈ c.perturbs, p.2 = g) ∧
      ∃ f ∈ m.perturbations, f.id = g ∧ f.about ≠ c.about
  | .missingFaithful i g => ∃ c ∈ m.claims, c.id = i ∧ g ∈ c.faithful ∧
      ¬ ∃ f ∈ m.standIns, f.id = g
  | .aboutViaFaithful i g => ∃ c ∈ m.claims, c.id = i ∧ g ∈ c.faithful ∧
      ∃ f ∈ m.standIns, f.id = g ∧ f.about ≠ c.about
  | .aboutViaFailsIf i g => ∃ c ∈ m.claims, c.id = i ∧ (∃ p ∈ c.failsIf, p.2 = g) ∧
      ∃ f ∈ m.standIns, f.id = g ∧ f.about ≠ c.about
  | .bothRoles g i => ∃ c ∈ m.claims, c.id = i ∧ (∃ p ∈ c.failsIf, p.2 = g) ∧ g ∈ c.faithful
  | .controlNotFaithful g i k => ∃ c ∈ m.claims, c.id = i ∧ c.control? = some k ∧
      g ∈ c.faithful ∧ ¬ ∃ d ∈ m.claims, d.id = k ∧ g ∈ d.faithful
  | .noUnreachable a => (∃ c ∈ m.claims, c.isTest = true ∧ c.about = a) ∧
      a ∉ m.unreachable

/-- Well formed: no error holds. -/
def WF (m : Model C F A K) : Prop := ∀ e, ¬ Violates m e

instance (m : Model C F A K) (e : Err C F A K) : Decidable (Violates m e) := by
  cases e <;> unfold Violates <;> infer_instance

end Spec

section Checker

variable {C F A K : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K]

/-- The values that occur at least twice. -/
def repeated {X : Type} [DecidableEq X] (l : List X) : List X :=
  l.filter fun x => 2 ≤ l.count x

/-- Rules 1a and 1b: duplicate claim IDs, and duplicate IDs over stand-ins and
perturbations. -/
def idDupErrs (m : Model C F A K) : List (Err C F A K) :=
  (repeated (m.claims.map (·.id))).map .dupClaim ++
  (repeated ((m.standIns ++ m.perturbations).map (·.id))).map .dupWorld

/-- Rule 1: duplicate IDs and unreachable stand-ins. -/
def dupErrs (m : Model C F A K) : List (Err C F A K) :=
  idDupErrs m ++ (repeated m.unreachable).map .dupUnreachable

/-- Rules 2, 3 and 11, per claim with a control. -/
def controlErrs (m : Model C F A K) : List (Err C F A K) :=
  m.claims.flatMap fun c => c.control?.toList.flatMap fun k =>
    (if k = c.id ∨ !(m.claims.any fun d => d.id == k && d.isTest) then
      [.badControl c.id k] else []) ++
    (if m.claims.any (fun d => d.id == k && d.control?.isSome) then
      [.controlHasControl c.id k] else []) ++
    (if m.claims.any (fun d => d.id == k && d.about != c.about) then
      [.controlAbout c.id k] else [])

/-- Rules 12-17, per claim: no clauses, a repeated clause, a clause with
no wrong world, a clause key it doesn't declare, a cycle in `needs`, a
wrong world under two clauses. -/
def claimErrs (m : Model C F A K) : List (Err C F A K) :=
  m.claims.flatMap fun c =>
    (if c.clauses = [] then [.noClauses c.id] else []) ++
    (repeated c.clauses).map (.dupClause c.id) ++
    (if c.isTest then c.clauses.flatMap fun k =>
      if !(c.failsIf.any (·.1 == k)) && !(c.perturbs.any (·.1 == k)) then
        [.clauseNoWrongWorld c.id k] else []
     else []) ++
    ((c.failsIf ++ c.perturbs).map (·.1) ++ c.needs.map (·.1) ++ c.needs.map (·.2)).flatMap
      (fun k => if k ∉ c.clauses then [.undeclaredClause c.id k] else []) ++
    (c.needs.map (·.1)).flatMap (fun k =>
      if reachB c.needs c.clauses.length k k then [.needsCycle c.id k] else []) ++
    (c.failsIf ++ c.perturbs).flatMap fun p =>
      if (c.failsIf ++ c.perturbs).any (fun q => q.2 == p.2 && q.1 != p.1) then
        [.sharedWrongWorld c.id p.2] else []

/-- Rules 4b, 7b and 8, per claim and wrong-world stand-in. -/
def wrongWorldErrs (m : Model C F A K) : List (Err C F A K) :=
  m.claims.flatMap fun c =>
    c.failsIf.flatMap fun p =>
      (if !(m.standIns.any fun f => f.id == p.2) then [.missingStandIn c.id p.2] else []) ++
      (if m.standIns.any (fun f => f.id == p.2 && f.about != c.about) then
        [.aboutViaFailsIf c.id p.2] else []) ++
      (if p.2 ∈ c.faithful then [.bothRoles p.2 c.id] else [])

/-- Rules 18 and 19, per claim and perturbation. -/
def perturbErrs (m : Model C F A K) : List (Err C F A K) :=
  m.claims.flatMap fun c =>
    c.perturbs.flatMap fun p =>
      (if !(m.perturbations.any fun f => f.id == p.2) then
        [.missingPerturbation c.id p.2] else []) ++
      (if m.perturbations.any (fun f => f.id == p.2 && f.about != c.about) then
        [.aboutViaPerturb c.id p.2] else [])

/-- Rules 6, 7a and 9, per claim and faithful stand-in. -/
def faithfulErrs (m : Model C F A K) : List (Err C F A K) :=
  m.claims.flatMap fun c =>
    c.faithful.flatMap fun g =>
      (if !(m.standIns.any fun f => f.id == g) then [.missingFaithful c.id g] else []) ++
      (if m.standIns.any (fun f => f.id == g && f.about != c.about) then
        [.aboutViaFaithful c.id g] else []) ++
      c.control?.toList.flatMap fun k =>
        if !(m.claims.any fun d => d.id == k && g ∈ d.faithful) then
          [.controlNotFaithful g c.id k] else []

/-- Rule 10, per tested claim's `about`. -/
def unreachableErrs (m : Model C F A K) : List (Err C F A K) :=
  m.claims.flatMap fun c =>
    if c.isTest ∧ c.about ∉ m.unreachable then [.noUnreachable c.about] else []

/-- Every error for rules 2-19 (5 and 4a retired). -/
def ruleErrs (m : Model C F A K) : List (Err C F A K) :=
  controlErrs m ++ claimErrs m ++ wrongWorldErrs m ++ perturbErrs m ++ faithfulErrs m ++
    unreachableErrs m

/-- Every error, rule 1 included. -/
def allErrs (m : Model C F A K) : List (Err C F A K) := dupErrs m ++ ruleErrs m

/-- The validator. With duplicate claim or world IDs it reports only those,
since a Rust core keyed by ID can't judge the other rules then; otherwise
every error. Compared as a set: order and repeats carry no meaning. -/
def validate (m : Model C F A K) : List (Err C F A K) :=
  if idDupErrs m = [] then allErrs m else idDupErrs m

end Checker

end Nullius.Model
