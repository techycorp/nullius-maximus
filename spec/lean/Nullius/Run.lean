import Nullius.Validate
import Nullius.Setup

/-!
# Runs and the verdict: the definitions M3 mutants change

A run records what the wrappers saw; the verdict judges each claim per
tier (Decision 5: nothing combines the tiers). Two forms, like M1: the spec
(`FastGreen`, `RealTierGreen`) and the checker in the Rust shape
(`verdictFast`, `verdictRealTier`), proved to agree in `Nullius.Verdict`.
Kept apart from the theorems, like `Nullius.Setup`, with the named
statements and counterexample worlds the mutants' refutations use.

Decision 37: a test is per clause. The per-clause rows (`standIn`, `real`,
`proc`) hold one clause's outcome of one run; the unreachable stand-in's and the
control's rows are whole runs (`whole`, writer's call 2 of the clause
milestone plan). A one-clause run's whole outcome is its clause's
(`whole_singleton`).

Isolation (writer's call 3): in a wrong world filed under clause `k`,
clause `k` fails its assertion and every other clause passes, except a
clause that needs `k` (`Claim.needs`, direct only). Perturbations
(Decision 37) are judged in the real tier only, by isolation in the
claim's process; the fast tier never reads them (writer's call 6).

The runner's record (writer's call 1): per clause, not reached, passed or
failed (failed sticky), plus `errored`; `project` gives each clause's
outcome and `whole` the run's.
-/

namespace Nullius.Model

open Nullius.Control (Outcome Test)

/-- A whole run's outcome from its clauses' outcomes: a pass when every
clause passes (and there is one); otherwise an error when there are no
clauses or some clause errors; otherwise an assertion failure. So a
one-clause run's whole outcome is its clause's (`whole_singleton`). -/
def whole (os : List Outcome) : Outcome :=
  if os.isEmpty || os.contains .error then .error
  else if os.all (· == .pass) then .pass
  else .assertFail

/-- A clause's state in one run (writer's call 1). -/
inductive ClauseState where
  | notReached
  | passed
  | failed
  deriving DecidableEq, Repr

/-- The state after one more assertion of the clause, passing (`true`) or
failing: failed is sticky. -/
def ClauseState.note : ClauseState → Bool → ClauseState
  | .failed, _ => .failed
  | _, true => .passed
  | _, false => .failed

/-- What the runner records for one run: each declared clause's state, and
whether the run errored (anything but an assertion went wrong). -/
structure Record (K : Type) where
  errored : Bool
  state : K → ClauseState

/-- A clause's outcome from the record: an error if the run errored; else an
assertion failure if it failed; else a pass if it passed; else (not
reached) an error. -/
def project {K : Type} (r : Record K) (k : K) : Outcome :=
  if r.errored then .error
  else match r.state k with
    | .failed => .assertFail
    | .passed => .pass
    | .notReached => .error

/-- What one run of the suite recorded. `none` = the run didn't happen.
One `standIn` table for faithful and wrong-world runs: the same test against
the same stand-in through the same injection point is one run (rule 8 is what
keeps its two demands apart). -/
structure Run (C F A K : Type) where
  /-- fast suite: clause `j` of claim `i`'s test against stand-in `g`. -/
  standIn : C → K → F → Option Outcome
  /-- fast suite: claim `i`'s test against the unreachable stand-in of `about` `a`, a
  whole run. -/
  unreachable : C → A → Option Outcome
  /-- real tier: clause `j` of claim `i`'s test (or quote check) against the
  subject. -/
  real : C → K → Option Outcome
  /-- real tier: control `k`, run first in claim `i`'s process (Q26), a
  whole run. -/
  ctl : C → C → Option Outcome
  /-- real tier: clause `j` of claim `i`'s test against wrong-world stand-in
  or perturbation `g` (one ID space), in claim `i`'s process. -/
  proc : C → K → F → Option Outcome

section Spec

variable {C F A K : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K]

/-- Isolation, the spec: in a run in a wrong world filed under clause `k`,
whose clause `j` gave `row j`, clause `k` fails its assertion, and every
other clause of `c` that doesn't need `k` passes. -/
def Isolated (c : Claim C F A K) (k : K) (row : K → Option Outcome) : Prop :=
  row k = some .assertFail ∧
    ∀ j ∈ c.clauses, j ≠ k → (j, k) ∉ c.needs → row j = some .pass

instance (c : Claim C F A K) (k : K) (row : K → Option Outcome) :
    Decidable (Isolated c k row) := by
  unfold Isolated; infer_instance

/-- Fast-suite verdict, the spec: every clause passes against each faithful
stand-in; each wrong-world stand-in meets isolation under the clause it is listed
under; with no control, the unreachable stand-in's whole run doesn't pass. -/
def FastGreen (r : Run C F A K) (c : Claim C F A K) : Prop :=
  match c.evidence with
  | .unverifiedSource => True
  | .verifiedTest k fa fs _ =>
    (∀ g ∈ fa, ∀ j ∈ c.clauses, r.standIn c.id j g = some .pass) ∧
    (∀ p ∈ fs, Isolated c p.1 (r.standIn c.id · p.2)) ∧
    (k = none → r.unreachable c.id c.about = some .assertFail ∨
      r.unreachable c.id c.about = some .error)

/-- Real-tier verdict, the spec: every clause passes against the real
subject; the control's whole run passes; with no faithful stand-in, each
wrong-world stand-in meets isolation in the claim's process (Decision 33); and
each perturbation does, always. -/
def RealTierGreen (r : Run C F A K) (c : Claim C F A K) : Prop :=
  (∀ j ∈ c.clauses, r.real c.id j = some .pass) ∧
    (∀ k, c.control? = some k → r.ctl c.id k = some .pass) ∧
    (c.faithful = [] → ∀ p ∈ c.failsIf, Isolated c p.1 (r.proc c.id · p.2)) ∧
    (∀ p ∈ c.perturbs, Isolated c p.1 (r.proc c.id · p.2))

/-- Isolation, the checker. -/
def isolatedB (c : Claim C F A K) (k : K) (row : K → Option Outcome) : Bool :=
  row k == some .assertFail &&
    c.clauses.all fun j => j == k || c.needs.contains (j, k) || row j == some .pass

/-- The checker, per object, in the Rust shape. -/
def verdictFast (r : Run C F A K) (c : Claim C F A K) : Bool :=
  match c.evidence with
  | .unverifiedSource => true
  | .verifiedTest k fa fs _ =>
    fa.all (fun g => c.clauses.all fun j => r.standIn c.id j g == some .pass) &&
    fs.all (fun p => isolatedB c p.1 (r.standIn c.id · p.2)) &&
    (k.isSome || r.unreachable c.id c.about == some .assertFail ||
      r.unreachable c.id c.about == some .error)

def verdictRealTier (r : Run C F A K) (c : Claim C F A K) : Bool :=
  c.clauses.all (fun j => r.real c.id j == some .pass) &&
    (c.control?.all fun k => r.ctl c.id k == some .pass) &&
    (!c.faithful.isEmpty || c.failsIf.all (fun p => isolatedB c p.1 (r.proc c.id · p.2))) &&
    c.perturbs.all (fun p => isolatedB c p.1 (r.proc c.id · p.2))

end Spec


/-- The clauses of the claim with ID `i` (the first, if IDs repeat); none
if there is no such claim. -/
def Model.clausesOf {C F A K : Type} [DecidableEq C] (m : Model C F A K) (i : C) : List K :=
  ((m.claims.find? (·.id == i)).map (·.clauses)).getD []

/-- A world the runs come from: a test per claim and clause, stand-ins and unreachable stand-ins
as subjects, one fast-suite setup, and in the real tier one setup per
claim's process (`eProc i`), where the claim's control also runs (Q26). -/
structure World (C F A K E V : Type) where
  test : C → K → Test E V
  standInV : F → V
  unreachableV : A → V
  eStandIn : E
  eProc : C → E
  vReal : V
  /-- Each perturbation's value (Decision 37), made from the real value in
  the claim's process. -/
  perturbV : F → V

/-- The run the wrapper records in world `w`. A stand-in or unreachable stand-in not in the model
can't be run against. The unreachable stand-in's and the control's rows are whole runs
over the clauses the model gives their claim. -/
def Run.ofTests {C F A K E V : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A]
    (m : Model C F A K) (w : World C F A K E V) : Run C F A K where
  standIn i j g := if m.standIns.any (·.id == g) then some (w.test i j w.eStandIn (w.standInV g)) else none
  unreachable i a := if a ∈ m.unreachable then
    some (whole ((m.clausesOf i).map fun j => w.test i j w.eStandIn (w.unreachableV a))) else none
  real i j := some (w.test i j (w.eProc i) w.vReal)
  ctl i k := some (whole ((m.clausesOf k).map fun j => w.test k j (w.eProc i) w.vReal))
  proc i j g := if m.standIns.any (·.id == g) then some (w.test i j (w.eProc i) (w.standInV g))
    else if m.perturbations.any (·.id == g) then some (w.test i j (w.eProc i) (w.perturbV g))
    else none


open Nullius.Control in
/-- The honest-world assumptions for claim `c` in `w`: the M2 premises the
verdict can't discharge, per clause of `c`, the cover on whole runs. -/
structure Honest {C F A K E V : Type} (ok : E → Prop) (w : World C F A K E V)
    (c : Claim C F A K) : Prop where
  brokenIgnores : ∀ j ∈ c.clauses, BrokenIgnoresSubject ok (w.test c.id j)
  injection : ∀ j ∈ c.clauses, ThroughInjection ok (w.test c.id j)
  /-- Decision 24: if a broken setup can pass the whole test, so does the
  unreachable stand-in (`unreachable_stand_ins_rule_out_flag`'s cover, in its weakest form). -/
  cover : c.control? = none → ∀ e v, ¬ ok e →
    whole (c.clauses.map fun j => w.test c.id j e v) = .pass →
    whole (c.clauses.map fun j => w.test c.id j w.eStandIn (w.unreachableV c.about)) = .pass

open Nullius.Control in
/-- The bridge's assertion half: with clause `j`'s test made of a probe and
an assertion, a green fast verdict on a claim with a faithful stand-in shows
the assertion tells two observations apart (the negative control did its
job), for each clause a wrong-world stand-in is listed under. Named for
refutations. -/
def BridgeAssertion : Prop :=
  ∀ {E V O : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V)
    (probe : E → V → Option O) (assert : O → Bool),
    WF m → ∀ c ∈ m.claims, c.isTest = true → c.faithful ≠ [] →
    ∀ j, (∃ g, (j, g) ∈ c.failsIf) →
    w.test c.id j = ofProbe probe assert →
    FastGreen (Run.ofTests m w) c →
    ∃ o o', assert o = true ∧ assert o' = false

open Nullius.Control in
/-- The counterproof's test shape for claim `c` with control `k` in `w`
(`bridge_control`'s premises, used by `bridge_control_shape`): one
observation, which a broken setup makes the same at every input, read by a
clause of the claim and a clause of the control at their inputs, with
different expected answers. -/
def ControlShape {C F A K E V : Type} [DecidableEq C] (ok : E → Prop) (m : Model C F A K)
    (w : World C F A K E V) (c : Claim C F A K) (k : C) : Prop :=
  ∃ (I : Type) (obs : E → V → I → Nat) (x x' : I) (claimed allowed : Nat),
    (∀ e v i i', ¬ ok e → obs e v i = obs e v i') ∧ claimed ≠ allowed ∧
    (∃ j ∈ c.clauses, w.test c.id j = claimTest obs x claimed) ∧
    (∃ j ∈ m.clausesOf k, w.test k j = controlTest obs x' allowed)

open Nullius.Control in
/-- Theorem 4, honest form: every WF model has a world, with a broken setup
apart from the healthy stand-in and process setups, meeting every assumption of
the bridge, in which every claim is green. That includes `bridge_control`'s:
each claim with a control has the counterproof's test shape
(`ControlShape`). Named for mutant refutations. -/
def NonVacuous : Prop :=
  ∀ (m : Model Nat Nat Nat Nat), WF m →
    ∃ (E V : Type) (ok : E → Prop) (w : World Nat Nat Nat Nat E V),
      (∃ e, ¬ ok e) ∧ ok w.eStandIn ∧ (∀ i, ok (w.eProc i)) ∧
      ∀ c ∈ m.claims, Honest ok w c ∧
        (∀ k, c.control? = some k → ControlShape ok m w c k) ∧
        FastGreen (Run.ofTests m w) c ∧ RealTierGreen (Run.ofTests m w) c

open Nullius.Control in
/-- The bridge, control-none half, end to end, for a claim with a faithful
stand-in and each clause a wrong-world stand-in is listed under. Named for
refutations. -/
def BridgeNone : Prop :=
  ∀ {E V : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V) (ok : E → Prop),
    WF m → ∀ c ∈ m.claims, c.isTest = true → c.control? = none → c.faithful ≠ [] →
    ∀ j, (∃ g, (j, g) ∈ c.failsIf) →
    Honest ok w c →
    FastGreen (Run.ofTests m w) c → RealTierGreen (Run.ofTests m w) c →
    ok w.eStandIn ∧ ok (w.eProc c.id) ∧ ¬ IgnoresSubject (w.test c.id j) (w.eProc c.id)

open Nullius.Control in
/-- The bridge's assertion half from both tiers, for every tested claim, a
faithful stand-in or not, and each clause a wrong-world stand-in is listed under:
the real run's pass and a wrong-world assertion failure show the assertion
tells two observations apart. Named for refutations. -/
def BridgeAssertionBothTiers : Prop :=
  ∀ {E V O : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V)
    (probe : E → V → Option O) (assert : O → Bool),
    WF m → ∀ c ∈ m.claims, c.isTest = true →
    ∀ j, (∃ g, (j, g) ∈ c.failsIf) →
    w.test c.id j = ofProbe probe assert →
    FastGreen (Run.ofTests m w) c → RealTierGreen (Run.ofTests m w) c →
    ∃ o o', assert o = true ∧ assert o' = false

open Nullius.Control in
/-- Decision 33's bridge: in a real-tier green tested claim with no faithful
stand-in, each clause a wrong-world stand-in is listed under depends on the subject
in the claim's process setup. No assumption about the world: no control, no
cover, nothing about broken setups. -/
def BridgeInProcess : Prop :=
  ∀ {E V : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V),
    WF m → ∀ c ∈ m.claims, c.isTest = true → c.faithful = [] →
    ∀ j, (∃ g, (j, g) ∈ c.failsIf) →
    RealTierGreen (Run.ofTests m w) c →
    ¬ IgnoresSubject (w.test c.id j) (w.eProc c.id)

open Nullius.Control in
/-- Decision 33's bridge, health half: if, besides, broken setups ignore
the subject in such a clause, the claim's process setup is healthy. The
claim's process often breaks that premise
(`in_process_needs_broken_ignores_subject`). -/
def BridgeInProcessHealthy : Prop :=
  ∀ {E V : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V) (ok : E → Prop),
    WF m → ∀ c ∈ m.claims, c.isTest = true → c.faithful = [] →
    ∀ j, (∃ g, (j, g) ∈ c.failsIf) →
    BrokenIgnoresSubject ok (w.test c.id j) →
    RealTierGreen (Run.ofTests m w) c →
    ok (w.eProc c.id)

open Nullius.Control in
/-- Decision 33, assertion half: with clause `j`'s test as probe and
assertion, a real-tier green claim with no faithful stand-in shows the
assertion telling two observations apart, both in the claim's process
setup. -/
def BridgeAssertionInProcess : Prop :=
  ∀ {E V O : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V)
    (probe : E → V → Option O) (assert : O → Bool),
    WF m → ∀ c ∈ m.claims, c.isTest = true → c.faithful = [] →
    ∀ j, (∃ g, (j, g) ∈ c.failsIf) →
    w.test c.id j = ofProbe probe assert →
    RealTierGreen (Run.ofTests m w) c →
    ∃ o o', probe (w.eProc c.id) w.vReal = some o ∧ assert o = true ∧
      ∃ g, (j, g) ∈ c.failsIf ∧ probe (w.eProc c.id) (w.standInV g) = some o' ∧ assert o' = false

open Nullius.Control in
/-- The bridge, control-none half, for every tested claim (a faithful stand-in
or not): the unreachable run and the unreachable stand-in's cover show the claim's process setup
healthy. What `green_none_proves_claim` rests on. Named for refutations. -/
def BridgeNoneReal : Prop :=
  ∀ {E V : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V) (ok : E → Prop),
    WF m → ∀ c ∈ m.claims, c.isTest = true → c.control? = none →
    Honest ok w c →
    FastGreen (Run.ofTests m w) c → RealTierGreen (Run.ofTests m w) c →
    ok (w.eProc c.id)

open Nullius.Control in
/-- The real-tier bridge for a perturbation (Decision 37): in a well-formed
model, a real-tier green claim's clause `k`, for each perturbation `p`
listed under it, passes against the real subject and fails its assertion
against `p`'s value, both in the claim's process, so it depends on the
subject there. No assumption about the world. Named for refutations. -/
def BridgePerturbation : Prop :=
  ∀ {E V : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V),
    WF m → ∀ c ∈ m.claims, ∀ k p, (k, p) ∈ c.perturbs →
    RealTierGreen (Run.ofTests m w) c →
    w.test c.id k (w.eProc c.id) w.vReal = .pass ∧
      w.test c.id k (w.eProc c.id) (w.perturbV p) = .assertFail ∧
      ¬ IgnoresSubject (w.test c.id k) (w.eProc c.id)

open Nullius.Control in
/-- Counterexample world: broken setups pass everything, and so does the unreachable
stand-in; the real setup is broken. -/
def unreachablePassWorld : World Nat Nat Nat Nat Setup3F Subject where
  test _ _ e v := match e, v with
    | .broken, _ => .pass
    | _, .b => .assertFail
    | _, _ => .pass
  standInV g := if g = 1 then .b else .a
  unreachableV _ := .c
  eStandIn := .standIn
  eProc _ := .broken
  vReal := .a
  perturbV _ := .b

/-- One claim (0, clause 0, control none, wrong-world stand-in 1), faithful stand-in
0, an unreachable stand-in. -/
def oneClaim : Model Nat Nat Nat Nat :=
  ⟨[⟨0, 0, [0], [], .verifiedTest none [0] [(0, 1)] []⟩], [⟨0, 0⟩, ⟨1, 0⟩], [], [0]⟩

/-- One tested claim with no faithful stand-in, control none, wrong-world stand-in 1
under clause 0. -/
def nfClaim : Claim Nat Nat Nat Nat := ⟨0, 0, [0], [], .verifiedTest none [] [(0, 1)] []⟩

def noFaithfulModel : Model Nat Nat Nat Nat := ⟨[nfClaim], [⟨1, 0⟩], [], [0]⟩

open Nullius.Control in
/-- Counterexample world: the probe errors on everything but subject `a`,
and the assertion accepts everything (`error_leaves_assertion_unchecked`). -/
def errorProbe : Setup3F → Subject → Option Unit :=
  fun _ v => if v = .a then some () else none

open Nullius.Control in
def errorWorld : World Nat Nat Nat Nat Setup3F Subject where
  test _ _ := ofProbe errorProbe (fun _ => true)
  standInV g := if g = 1 then .b else .a
  unreachableV _ := .c
  eStandIn := .standIn
  eProc _ := .real
  vReal := .a
  perturbV _ := .b

open Nullius.Control in
/-- Counterexample world: the stand-in setup is broken and fails every
assertion; the healthy setups pass everything. -/
def brokenStandInWorld : World Nat Nat Nat Nat Setup3F Subject where
  test _ _ e _ := match e with
    | .broken => .assertFail
    | _ => .pass
  standInV g := if g = 1 then .b else .a
  unreachableV _ := .c
  eStandIn := .broken
  eProc _ := .real
  vReal := .a
  perturbV _ := .b

open Nullius.Control in
/-- Counterexample world: only the stand-in setup tells the wrong-world subject
apart; the claim's process setup is broken and passes everything (for the
mutant running the in-process run in the fast setup). -/
def sepWorld : World Nat Nat Nat Nat Setup3F Subject where
  test _ _ e v := match e, v with
    | .standIn, .b => .assertFail
    | _, _ => .pass
  standInV g := if g = 1 then .b else .a
  unreachableV _ := .c
  eStandIn := .standIn
  eProc _ := .broken
  vReal := .a
  perturbV _ := .b

open Nullius.Control in
/-- Counterexample world: every probe observes, every assertion fails. -/
def blindWorld : World Nat Nat Nat Nat Setup3F Subject where
  test _ _ := ofProbe (fun _ _ => some ()) (fun _ => false)
  standInV g := if g = 1 then .b else .a
  unreachableV _ := .c
  eStandIn := .standIn
  eProc _ := .real
  vReal := .a
  perturbV _ := .b

/-- One claim with a faithful stand-in (0), a wrong-world stand-in (1) and a
perturbation (2), all under clause 0. -/
def pertClaim : Claim Nat Nat Nat Nat := ⟨0, 0, [0], [], .verifiedTest none [0] [(0, 1)] [(0, 2)]⟩

def perturbModel : Model Nat Nat Nat Nat := ⟨[pertClaim], [⟨0, 0⟩, ⟨1, 0⟩], [⟨2, 0⟩], [0]⟩

/-- A run where claim 0 of `oneClaim` is green in both tiers, and would be with
a control too: every control run passes. In process, clause 0 fails its
assertion in every wrong world and every other clause passes. -/
def greenRun : Run Nat Nat Nat Nat :=
  ⟨fun _ j g => if g = 1 ∧ j = 0 then some .assertFail else some .pass, fun _ _ => some .error,
    fun _ _ => some .pass, fun _ _ => some .pass,
    fun _ j _ => if j = 0 then some .assertFail else some .pass⟩


/-- Stand-in 0 both faithful and wrong-world for claim 0 (rule 8 broken only). -/
def bothRolesModel : Model Nat Nat Nat Nat :=
  ⟨[⟨0, 0, [0], [], .verifiedTest none [0] [(0, 0)] []⟩], [⟨0, 0⟩], [], [0]⟩

/-- Every real run and every control's run passes, and every in-process run
fails its assertion; `realOneErrors` differs only in claim 1's own real run. -/
def allPass : Run Nat Nat Nat Nat := ⟨fun _ _ _ => some .pass, fun _ _ => none, fun _ _ => some .pass, fun _ _ => some .pass, fun _ _ _ => some .assertFail⟩
def realOneErrors : Run Nat Nat Nat Nat :=
  { allPass with real := fun i _ => if i = 1 then some .error else some .pass }

end Nullius.Model
