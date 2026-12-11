import Nullius.Run
import Nullius.Transfer
import Nullius.Rules

/-!
# Theorem 3 (the verdict), its liveness, and the bridge

Per clause (Decision 37): the verdict reads each clause's rows, and the
unreachable and control rows are whole runs (`whole_pass_iff`, `whole_singleton`).
The bridges below hold for each clause a wrong-world stand-in is listed under;
with one clause per claim they are today's.

* Theorem 3: the checker is the spec, per tier (`verdictFast_iff`,
  `verdictRealTier_iff`), plus the decisions it encodes as lemmas: an `error`
  against a wrong-world stand-in is never green (Q24), an unreachable-run pass never is
  (Decision 24), and the verdict reads only the claim's own rows, the
  control's run in the claim's process included, never the control's own
  run (Q26, `real_tier_frame`, `fast_frame`).
* Liveness (`fast_live`, `real_tier_live`): each check that can fail in a
  well-formed model fails alone, so such a check dropped from both forms
  is caught; and a claim with no faithful stand-in can be green (Q52 b).
* Q41's run-time half (`faithful_stand_in_passes_control`): a faithful stand-in of
  a claim with a control passes the control's test, if the control is
  green (that a refusing stand-in fails that test is the author's word).
* The bridge: a green verdict on a run built from tests discharges the
  premises of the M2 theorems. Control none, with a faithful stand-in: the
  stand-in setup and the claim's process setup are healthy and the test
  depends on the subject there (`bridge_none`). Control none, with or
  without one: the claim's process setup is healthy (`bridge_none_real`),
  and with a sound test the claim is true (`green_none_proves_claim`),
  from the real run, the unreachable run and the unreachable stand-in's cover alone. The
  assertion tells two observations apart: from the fast tier with a
  faithful stand-in (`bridge_assertion`), from both tiers without
  (`bridge_assertion_both_tiers`), and from the claim's process alone
  (`bridge_assertion_in_process`, Decision 33). Without a faithful stand-in:
  the real tier also runs each wrong-world stand-in in the claim's process
  (Decision 33), so the test depends on the subject there and, if broken
  setups ignore the subject, that setup is healthy (`bridge_in_process`);
  a test ignoring the subject in its process is caught
  (`in_process_catches_subject_blind`); the stand-in setup still goes unchecked
  (`no_faithful_leaves_stand_in_setup_unchecked`, Q52 b's accepted limit); and
  breakage that hits the real run but not the stand-in (missing credentials
  giving the claimed answer) is not caught by the in-process run
  (`in_process_needs_broken_ignores_subject`). With a control: the claim's process setup is
  healthy (Q26), if the claim and control tests share one observation (the
  author's "same setup"), expect different outcomes, and breakage hits
  every input alike (`bridge_control`). The stand-in runs contribute a healthy
  stand-in setup and a test that depends on the subject, not the claim's truth
  (`checks_do_not_prove_soundness`).
-/

namespace Nullius.Model

open Nullius.Control

/-! ## Whole runs and the clauses a model gives a claim -/

/-- A whole run passes exactly when it has a clause and every clause passes. -/
theorem whole_pass_iff (os : List Outcome) :
    whole os = .pass ↔ os ≠ [] ∧ ∀ o ∈ os, o = .pass := by
  unfold whole
  by_cases h1 : (os.isEmpty || os.contains .error) = true
  · simp only [h1, ↓reduceIte, reduceCtorEq, false_iff, not_and]
    intro hne hall
    rcases Bool.or_eq_true_iff.mp h1 with h | h
    · exact hne (List.isEmpty_iff.mp h)
    · cases hall _ (by simpa using h)
  · simp only [h1, Bool.false_eq_true, ↓reduceIte]
    simp only [Bool.or_eq_true, List.isEmpty_iff, List.contains_iff_mem, not_or] at h1
    split <;> rename_i h <;> simp only [List.all_eq_true, beq_iff_eq] at h
    · exact ⟨fun _ => ⟨h1.1, h⟩, fun _ => rfl⟩
    · simp only [reduceCtorEq, false_iff, not_and]
      exact fun _ hall => h hall

/-- A one-clause run's whole outcome is its clause's. -/
theorem whole_singleton (o : Outcome) : whole [o] = o := by
  cases o <;> rfl

/-! ## The record and its projection (writer's call 1) -/

/-- A clause's state after a sequence of assertions is failed exactly when
it started failed or some assertion failed: failed is sticky. -/
theorem note_failed_iff (bs : List Bool) (s : ClauseState) :
    bs.foldl ClauseState.note s = .failed ↔ s = .failed ∨ false ∈ bs := by
  induction bs generalizing s with
  | nil => simp
  | cons b bs ih =>
    rw [List.foldl_cons, ih]
    cases s <;> cases b <;> simp [ClauseState.note]

/-- A clause projects to a pass exactly when the run didn't error and the
clause passed. -/
theorem project_pass_iff {K : Type} (r : Record K) (k : K) :
    project r k = .pass ↔ r.errored = false ∧ r.state k = .passed := by
  unfold project
  cases r.errored <;> cases r.state k <;> simp

/-- An errored run projects every clause to an error (Q66 b: a clause that
fails before the run errors is red). -/
theorem project_errored {K : Type} (r : Record K) (h : r.errored = true) (k : K) :
    project r k = .error := by
  simp [project, h]

/-- The whole run of a record passes exactly when it has a clause, didn't
error, and every clause passed. -/
theorem whole_project_pass_iff {K : Type} (r : Record K) (ks : List K) :
    whole (ks.map (project r)) = .pass ↔
      ks ≠ [] ∧ r.errored = false ∧ ∀ k ∈ ks, r.state k = .passed := by
  rw [whole_pass_iff]
  simp only [ne_eq, List.map_eq_nil_iff, List.mem_map, forall_exists_index, and_imp,
    forall_apply_eq_imp_iff₂, project_pass_iff]
  constructor
  · rintro ⟨hne, hall⟩
    obtain ⟨k, hk⟩ := List.exists_mem_of_ne_nil _ hne
    exact ⟨hne, (hall k hk).1, fun j hj => (hall j hj).2⟩
  · rintro ⟨hne, he, hall⟩
    exact ⟨hne, fun j hj => ⟨he, hall j hj⟩⟩

/-- Surjectivity: every per-clause outcome vector is the projection of some
record ("not reached" gives any error), so every world of the model is one
a runner can record. -/
theorem project_surjective {K : Type} (o : K → Outcome) :
    ∃ r : Record K, ∀ k, project r k = o k := by
  refine ⟨⟨false, fun k => match o k with
    | .pass => .passed | .assertFail => .failed | .error => .notReached⟩, fun k => ?_⟩
  unfold project
  cases h : o k <;> simp [h]

/-- The record, the projection and `whole` on examples: failed stays
failed whichever order the assertions came in; not reached is an error;
an errored run is an error; a whole run reads every clause. -/
theorem record_live :
    [true, false].foldl ClauseState.note .notReached = .failed ∧
    [false, true].foldl ClauseState.note .notReached = .failed ∧
    [true, true].foldl ClauseState.note .notReached = .passed ∧
    ([] : List Bool).foldl ClauseState.note .notReached = .notReached ∧
    project (⟨false, fun _ => .notReached⟩ : Record Nat) 0 = .error ∧
    project (⟨false, fun _ => .failed⟩ : Record Nat) 0 = .assertFail ∧
    project (⟨false, fun _ => .passed⟩ : Record Nat) 0 = .pass ∧
    project (⟨true, fun _ => .passed⟩ : Record Nat) 0 = .error ∧
    whole [.pass, .assertFail] = .assertFail ∧ whole [.assertFail, .pass] = .assertFail ∧
    whole [.pass, .error] = .error ∧ whole [.pass, .pass] = .pass ∧ whole [] = .error := by
  decide


section Clauses

variable {C F A K : Type} [DecidableEq C]

/-- `clausesOf` reads some claim of the model with that ID, or gives none. -/
theorem clausesOf_spec (m : Model C F A K) (i : C) :
    m.clausesOf i = [] ∨ ∃ d ∈ m.claims, d.id = i ∧ m.clausesOf i = d.clauses := by
  unfold Model.clausesOf
  cases h : m.claims.find? (·.id == i) with
  | none => simp
  | some d =>
    have hd := List.mem_of_find?_eq_some h
    have hid := List.find?_some h
    simp at hid
    exact Or.inr ⟨d, hd, hid, rfl⟩

variable [DecidableEq F] [DecidableEq A] [DecidableEq K]

/-- In a well-formed model, `clausesOf` gives each claim its own clauses. -/
theorem clausesOf_eq {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) : m.clausesOf c.id = c.clauses := by
  unfold Model.clausesOf
  cases h : m.claims.find? (·.id == c.id) with
  | none =>
    have := List.find?_eq_none.mp h c hc
    simp at this
  | some d =>
    have hd := List.mem_of_find?_eq_some h
    have hid := List.find?_some h
    simp at hid
    simp [claim_unique hwf hd hc hid]

end Clauses

section T3

variable {C F A K : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K]

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] in
/-- Isolation: the checker is the spec. -/
theorem isolatedB_iff (c : Claim C F A K) (k : K) (row : K → Option Outcome) :
    isolatedB c k row = true ↔ Isolated c k row := by
  unfold isolatedB Isolated
  simp only [Bool.and_eq_true, beq_iff_eq, List.all_eq_true, Bool.or_eq_true,
    List.contains_iff_mem]
  refine and_congr_right fun _ => forall₂_congr fun j _ => ?_
  by_cases h1 : j = k <;> by_cases h2 : (j, k) ∈ c.needs <;> simp [h1, h2]

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] in
/-- Theorem 3a: the checker is the spec (fast suite). -/
theorem verdictFast_iff (r : Run C F A K) (c : Claim C F A K) :
    verdictFast r c = true ↔ FastGreen r c := by
  unfold verdictFast FastGreen
  cases c.evidence with
  | unverifiedSource => simp
  | verifiedTest k fa fs _ =>
    cases k <;> simp [List.all_eq_true, and_assoc, isolatedB_iff] <;> grind

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] in
theorem verdictRealTier_iff (r : Run C F A K) (c : Claim C F A K) :
    verdictRealTier r c = true ↔ RealTierGreen r c := by
  unfold verdictRealTier RealTierGreen
  cases c.control? <;> simp [List.all_eq_true, isolatedB_iff] <;> grind

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- Q24 a: a wrong-world run ending in `error` is never green. -/
theorem wrong_world_error_not_green (r : Run C F A K)
    {c : Claim C F A K} {k fa fs ps} (he : c.evidence = .verifiedTest k fa fs ps) {j : K}
    {g : F} (hg : (j, g) ∈ fs) (hr : r.standIn c.id j g = some .error) : ¬ FastGreen r c := by
  unfold FastGreen; rw [he]
  rintro ⟨-, hw, -⟩
  have := (hw _ hg).1; simp only at this; rw [hr] at this; cases this

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- Decision 24: a control-none claim passing its unreachable run is never green. -/
theorem unreachable_pass_not_green (r : Run C F A K)
    {c : Claim C F A K} {fa fs ps} (he : c.evidence = .verifiedTest none fa fs ps)
    (hr : r.unreachable c.id c.about = some .pass) : ¬ FastGreen r c := by
  unfold FastGreen; rw [he]
  rintro ⟨-, -, hd⟩
  rcases hd rfl with h | h <;> rw [hr] at h <;> cases h

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- `isolation_unpacks`: a fast-green claim's wrong-world stand-in `g` listed
under clause `k` fails `k`'s assertion, and every other clause that doesn't
need `k` passes against it. -/
theorem isolation_unpacks {r : Run C F A K} {c : Claim C F A K} (hF : FastGreen r c)
    {k : K} {g : F} (hg : (k, g) ∈ c.failsIf) :
    r.standIn c.id k g = some .assertFail ∧
      ∀ j ∈ c.clauses, j ≠ k → (j, k) ∉ c.needs → r.standIn c.id j g = some .pass := by
  unfold FastGreen at hF
  cases he : c.evidence with
  | unverifiedSource => simp [Claim.failsIf, he] at hg
  | verifiedTest _ _ fs _ =>
    rw [he] at hF
    exact hF.2.1 _ (by simpa [Claim.failsIf, he] using hg)

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- The same in the claim's process for a perturbation, from the real tier. -/
theorem isolation_unpacks_perturbation {r : Run C F A K} {c : Claim C F A K}
    (hV : RealTierGreen r c) {k : K} {p : F} (hp : (k, p) ∈ c.perturbs) :
    r.proc c.id k p = some .assertFail ∧
      ∀ j ∈ c.clauses, j ≠ k → (j, k) ∉ c.needs → r.proc c.id j p = some .pass :=
  hV.2.2.2 _ hp

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- `careless_world_red`: a wrong-world stand-in listed under `k` that breaks
every clause (no clause passes against it) is red in the fast tier when
some other clause doesn't need `k`. -/
theorem careless_world_red (r : Run C F A K) {c : Claim C F A K} {k : K} {g : F}
    (hg : (k, g) ∈ c.failsIf) (hBreaks : ∀ j ∈ c.clauses, r.standIn c.id j g ≠ some .pass)
    (hOther : ∃ j ∈ c.clauses, j ≠ k ∧ (j, k) ∉ c.needs) : ¬ FastGreen r c := by
  intro hF
  obtain ⟨j, hj, hjk, hn⟩ := hOther
  exact hBreaks j hj ((isolation_unpacks hF hg).2 j hj hjk hn)

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- The same for a perturbation, in the real tier. -/
theorem careless_perturbation_red (r : Run C F A K) {c : Claim C F A K} {k : K} {p : F}
    (hp : (k, p) ∈ c.perturbs) (hBreaks : ∀ j ∈ c.clauses, r.proc c.id j p ≠ some .pass)
    (hOther : ∃ j ∈ c.clauses, j ≠ k ∧ (j, k) ∉ c.needs) : ¬ RealTierGreen r c := by
  intro hV
  obtain ⟨j, hj, hjk, hn⟩ := hOther
  exact hBreaks j hj ((isolation_unpacks_perturbation hV hp).2 j hj hjk hn)

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- `careless_world_red`'s premise always holds at a root clause of a claim
with a second clause: nothing needs a root clause. -/
theorem root_has_other {c : Claim C F A K} {k : K} (hroot : ∀ j ∈ c.clauses, (j, k) ∉ c.needs)
    {j : K} (hj : j ∈ c.clauses) (hjk : j ≠ k) :
    ∃ j ∈ c.clauses, j ≠ k ∧ (j, k) ∉ c.needs :=
  ⟨j, hj, hjk, hroot j hj⟩

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- Q26 frame: the real-tier verdict reads only
 the claim's own runs and the
control's run in the claim's process, never the control's own run. -/
theorem real_tier_frame (r r' : Run C F A K) (c : Claim C F A K)
    (hReal : ∀ j, r.real c.id j = r'.real c.id j) (hCtl : ∀ k, r.ctl c.id k = r'.ctl c.id k)
    (hProc : ∀ j g, r.proc c.id j g = r'.proc c.id j g) :
    RealTierGreen r c ↔ RealTierGreen r' c := by
  unfold RealTierGreen; simp [hReal, hCtl, hProc]

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- Fast frame: a claim's fast verdict reads only its own rows (not its

control's). -/
theorem fast_frame (r r' : Run C F A K) (c : Claim C F A K)
    (hStandIn : ∀ j g, r.standIn c.id j g = r'.standIn c.id j g)
    (hUnreachable : r.unreachable c.id c.about = r'.unreachable c.id c.about) :
    FastGreen r c ↔ FastGreen r' c := by
  unfold FastGreen; cases c.evidence <;> simp [hStandIn, hUnreachable]

/-- Q41's third hole, run-time half (rule 9 + "every faithful stand-in"): a

faithful stand-in of a claim with a control passes every clause of the
control's test. -/
theorem faithful_stand_in_passes_control {m : Model C F A K} (hwf : WF m) (r : Run C F A K)
    {c d : Claim C F A K} (hc : c ∈ m.claims) (hd : d ∈ m.claims)
    (hk : c.control? = some d.id) (hG : FastGreen r d)
    {g : F} (hg : g ∈ c.faithful) :
    ∀ j ∈ d.clauses, r.standIn d.id j g = some .pass := by
  obtain ⟨d', hd', hid, hdg⟩ : ∃ d' ∈ m.claims, d'.id = d.id ∧ g ∈ d'.faithful :=
    Classical.byContradiction fun hn =>
      hwf (.controlNotFaithful g c.id d.id) ⟨c, hc, rfl, hk, hg, hn⟩
  obtain rfl := claim_unique hwf hd' hd hid
  unfold FastGreen at hG
  unfold Claim.faithful at hdg
  split at hG
  · simp_all
  · rename_i heq; rw [heq] at hdg; exact hG.1 g hdg

/-- Theorem 3b, fast tier: `greenRun` is green for claim 0 of `oneClaim`, and
each one-row change that breaks one check (faithful run, wrong-world run,
unreachable run, or a run that didn't happen) makes it red; a claim with a
control skips the unreachable run; a claim with no faithful stand-in is green
(Decision 31); and with two clauses, a faithful run failing the second
clause only, or not happening for it, makes it red.

Isolation (writer's call 3): a wrong-world stand-in breaking both clauses of
`c2` is red (the careless world); with clause 1 needing clause 0 (`cn`) it
is green (the exempt dependent); the other clause erroring or not running
there is red; a clause needing another only through a third is not exempt
(`c3`); a dependent is exempt only in the worlds of the clause it needs,
and its exemption frees no other clause (`c3b`, `cx`). A perturbation's
rows are never read in the fast tier (`cp`). -/
theorem fast_live :
    let c : Claim Nat Nat Nat Nat := ⟨0, 0, [0], [], .verifiedTest none [0] [(0, 1)] []⟩
    let c2 : Claim Nat Nat Nat Nat := ⟨0, 0, [0, 1], [], .verifiedTest none [0] [(0, 1)] []⟩
    let cn : Claim Nat Nat Nat Nat := ⟨0, 0, [0, 1], [(1, 0)], .verifiedTest none [0] [(0, 1)] []⟩
    let c3 : Claim Nat Nat Nat Nat :=
      ⟨0, 0, [0, 1, 2], [(1, 0), (2, 1)], .verifiedTest none [0] [(0, 1)] []⟩
    let c3b : Claim Nat Nat Nat Nat := ⟨0, 0, [0, 1, 2], [(1, 0)], .verifiedTest none [0] [(0, 1)] []⟩
    let cx : Claim Nat Nat Nat Nat := ⟨0, 0, [0, 1, 2], [(1, 2)], .verifiedTest none [0] [(0, 1)] []⟩
    let cp : Claim Nat Nat Nat Nat := ⟨0, 0, [0], [], .verifiedTest none [0] [(0, 1)] [(0, 3)]⟩
    let careless : Run Nat Nat Nat Nat :=
      { greenRun with standIn := fun _ _ g => if g = 1 then some .assertFail else some .pass }
    let otherErrs : Run Nat Nat Nat Nat :=
      { greenRun with standIn := fun _ j g =>
          if g = 1 then (if j = 0 then some .assertFail else some .error) else some .pass }
    verdictFast greenRun c = true ∧
    verdictFast { greenRun with standIn := fun _ _ _ => some .assertFail } c = false ∧
    verdictFast { greenRun with standIn := fun _ _ _ => some .pass } c = false ∧
    verdictFast
      { greenRun with standIn := fun _ _ g => if g = 1 then some Outcome.error else some Outcome.pass }
      c = false ∧
    verdictFast { greenRun with unreachable := fun _ _ => some .pass } c = false ∧
    verdictFast { greenRun with unreachable := fun _ _ => none } c = false ∧
    verdictFast { greenRun with standIn := fun _ _ _ => none } c = false ∧
    verdictFast
      { greenRun with standIn := fun _ _ g => if g = 1 then none else some Outcome.pass }
      c = false ∧
    verdictFast { greenRun with unreachable := fun _ _ => some .pass }
      ⟨0, 0, [0], [], .verifiedTest (some 1) [0] [(0, 1)] []⟩ = true ∧
    verdictFast greenRun ⟨0, 0, [0], [], .verifiedTest none [] [(0, 1)] []⟩ = true ∧
    verdictFast greenRun c2 = true ∧
    verdictFast
      { greenRun with standIn := fun _ j g =>
          if g = 0 ∧ j = 1 then some Outcome.assertFail else greenRun.standIn 0 j g } c2 = false ∧
    verdictFast
      { greenRun with standIn := fun _ j g => if g = 0 ∧ j = 1 then none else greenRun.standIn 0 j g }
      c2 = false ∧
    verdictFast careless c2 = false ∧
    verdictFast careless cn = true ∧
    verdictFast otherErrs c2 = false ∧
    verdictFast
      { greenRun with standIn := fun _ j g =>
          if g = 1 then (if j = 0 then some .assertFail else none) else some .pass } c2 = false ∧
    verdictFast otherErrs cn = true ∧
    verdictFast otherErrs c3 = false ∧
    verdictFast otherErrs c3b = false ∧
    verdictFast otherErrs cx = false ∧
    verdictFast greenRun c3 = true ∧
    verdictFast greenRun cp = true := by
  decide

/-- Theorem 3b, real tier: a claim with control 1 is green in `greenRun`,
and red when its own run or the control's run in its process isn't a
pass, or didn't happen; a source claim needs its real run too. A claim
with no faithful stand-in and two wrong-world stand-ins (Decision 33) is red when
either in-process run passes, errors or didn't happen; a claim with a
faithful stand-in ignores its in-process rows. With two clauses, the second
clause's real run erroring, or not happening, makes it red.

Isolation in the claim's process: a perturbation (`p2`, judged with a
faithful stand-in too) breaking both clauses, breaking neither, or erroring is
red; so is an in-process wrong-world stand-in breaking both clauses of a claim
with no faithful stand-in (`nf2`). -/
theorem real_tier_live :
    let c : Claim Nat Nat Nat Nat := ⟨0, 0, [0], [], .verifiedTest (some 1) [0] [(0, 1)] []⟩
    let nf : Claim Nat Nat Nat Nat := ⟨0, 0, [0], [], .verifiedTest none [] [(0, 1), (0, 2)] []⟩
    let nk : Claim Nat Nat Nat Nat := ⟨0, 0, [0], [], .verifiedTest (some 1) [] [(0, 2)] []⟩
    let c2 : Claim Nat Nat Nat Nat := ⟨0, 0, [0, 1], [], .verifiedTest (some 1) [0] [(0, 1)] []⟩
    let p2 : Claim Nat Nat Nat Nat := ⟨0, 0, [0, 1], [], .verifiedTest (some 1) [0] [(1, 1)] [(0, 3)]⟩
    let nf2 : Claim Nat Nat Nat Nat := ⟨0, 0, [0, 1], [], .verifiedTest none [] [(0, 1)] []⟩
    verdictRealTier greenRun c = true ∧
    verdictRealTier { greenRun with real := fun _ _ => some .error } c = false ∧
    verdictRealTier { greenRun with ctl := fun _ _ => some .error } c = false ∧
    verdictRealTier { greenRun with real := fun _ _ => none } c = false ∧
    verdictRealTier { greenRun with ctl := fun _ _ => none } c = false ∧
    verdictRealTier { greenRun with real := fun _ _ => none } ⟨0, 0, [0], [], .unverifiedSource⟩ = false ∧
    verdictRealTier greenRun nf = true ∧
    verdictRealTier { greenRun with proc := fun _ _ g => if g = 2 then some .pass else some .assertFail } nf = false ∧
    verdictRealTier { greenRun with proc := fun _ _ g => if g = 2 then some .error else some .assertFail } nf = false ∧
    verdictRealTier { greenRun with proc := fun _ _ g => if g = 2 then none else some .assertFail } nf = false ∧
    verdictRealTier { greenRun with proc := fun _ _ _ => some .pass } c = true ∧
    verdictRealTier greenRun nk = true ∧
    verdictRealTier { greenRun with proc := fun _ _ _ => some .pass } nk = false ∧
    verdictRealTier greenRun c2 = true ∧
    verdictRealTier { greenRun with real := fun _ j => if j = 1 then some .error else some .pass } c2 = false ∧
    verdictRealTier { greenRun with real := fun _ j => if j = 1 then none else some .pass } c2 = false ∧
    verdictRealTier greenRun p2 = true ∧
    verdictRealTier { greenRun with proc := fun _ _ _ => some .assertFail } p2 = false ∧
    verdictRealTier { greenRun with proc := fun _ _ _ => some .pass } p2 = false ∧
    verdictRealTier
      { greenRun with proc := fun _ j _ => if j = 0 then some .error else some .pass } p2 = false ∧
    verdictRealTier greenRun nf2 = true ∧
    verdictRealTier { greenRun with proc := fun _ _ _ => some .assertFail } nf2 = false := by
  decide

end T3

/-! ## Rows of `Run.ofTests` -/

section OfTests

variable {C F A K E V : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A]

theorem ofTests_standIn (m : Model C F A K) (w : World C F A K E V) {i : C} {j : K} {g : F}
    {o : Outcome} (h : (Run.ofTests m w).standIn i j g = some o) :
    w.test i j w.eStandIn (w.standInV g) = o := by
  simp only [Run.ofTests] at h
  split at h <;> simp_all

theorem ofTests_proc (m : Model C F A K) (w : World C F A K E V) {i : C} {j : K} {g : F}
    {o : Outcome} (h : (Run.ofTests m w).proc i j g = some o) (hg : ∃ f ∈ m.standIns, f.id = g) :
    w.test i j (w.eProc i) (w.standInV g) = o := by
  simp only [Run.ofTests] at h
  have : m.standIns.any (·.id == g) = true := by simpa using hg
  simp_all

theorem ofTests_proc_perturbation (m : Model C F A K) (w : World C F A K E V) {i : C} {j : K}
    {g : F} {o : Outcome} (h : (Run.ofTests m w).proc i j g = some o)
    (hg : ¬ ∃ f ∈ m.standIns, f.id = g) :
    w.test i j (w.eProc i) (w.perturbV g) = o := by
  simp only [Run.ofTests] at h
  have : m.standIns.any (·.id == g) = false := by simpa using hg
  simp only [this, Bool.false_eq_true, ↓reduceIte] at h
  split at h <;> simp_all


theorem ofTests_real (m : Model C F A K) (w : World C F A K E V) {i : C} {j : K}
    {o : Outcome} (h : (Run.ofTests m w).real i j = some o) :
    w.test i j (w.eProc i) w.vReal = o := by
  simpa [Run.ofTests] using h

end OfTests

/-! ## The bridge, assertion half -/

theorem bridge_assertion : BridgeAssertion := by
  intro E V O m w probe assert hwf c hc _ hfa j ⟨g, hg⟩ hT hF
  unfold FastGreen at hF
  have hj := failsIf_clause_declared hwf hc hg
  cases he : c.evidence with
  | unverifiedSource => simp [Claim.failsIf, he] at hg
  | verifiedTest k fa fs =>
    rw [he] at hF
    obtain ⟨hfaith, hwrong, -⟩ := hF
    obtain ⟨f, hf⟩ := List.exists_mem_of_ne_nil fa (by simpa [Claim.faithful, he] using hfa)
    have hgs : (j, g) ∈ fs := by simpa [Claim.failsIf, he] using hg
    have hP := ofTests_standIn m w (hfaith f hf j hj)
    have hW := ofTests_standIn m w (hwrong _ hgs).1
    rw [hT] at hP hW
    exact assertion_discriminates probe assert _ _ _ hP hW

/-! ## The bridge, control-none half -/

/-- The bridge, control-none half, for every tested claim, a faithful stand-in
or not: the claim's process setup is healthy. -/
theorem bridge_none_real : BridgeNoneReal := by
  intro E V m w ok hwf c hc ht hk hH hF hV
  unfold FastGreen at hF
  cases he : c.evidence with
  | unverifiedSource => simp [Claim.isTest, he] at ht
  | verifiedTest k fa fs =>
    rw [he] at hF
    have hk' : k = none := by simpa [Claim.control?, he] using hk
    obtain ⟨-, -, hunreachable⟩ := hF
    have hne := claim_has_clause hwf hc
    have hcl := clausesOf_eq hwf hc
    exact Classical.byContradiction fun hb => by
      have hall : whole (c.clauses.map fun j => w.test c.id j (w.eProc c.id) w.vReal) = .pass := by
        rw [whole_pass_iff]
        refine ⟨by simpa using hne, fun o ho => ?_⟩
        obtain ⟨j, hj, rfl⟩ := List.mem_map.mp ho
        exact ofTests_real m w (hV.1 j hj)
      have hsame := hH.cover hk (w.eProc c.id) w.vReal hb hall
      rcases hunreachable hk' with h | h <;>
        simp only [Run.ofTests, hcl] at h <;> split at h <;> simp_all

theorem bridge_none : BridgeNone := by
  intro E V m w ok hwf c hc ht hk hfa j ⟨g, hg⟩ hH hF hV
  have hOkReal := bridge_none_real m w ok hwf c hc ht hk hH hF hV
  have hj := failsIf_clause_declared hwf hc hg
  unfold FastGreen at hF
  cases he : c.evidence with
  | unverifiedSource => simp [Claim.isTest, he] at ht
  | verifiedTest k fa fs =>
    rw [he] at hF
    obtain ⟨hfaith, hwrong, -⟩ := hF
    obtain ⟨f, hf⟩ := List.exists_mem_of_ne_nil fa (by simpa [Claim.faithful, he] using hfa)
    have hgs : (j, g) ∈ fs := by simpa [Claim.failsIf, he] using hg
    have hP := ofTests_standIn m w (hfaith f hf j hj)
    have hW := ofTests_standIn m w (hwrong _ hgs).1
    have hOkStandIn := pair_shows_setup_healthy ok _ (hH.brokenIgnores j hj) _ _ _ hP hW
    exact ⟨hOkStandIn, hOkReal,
      (stand_in_runs_transfer ok _ (hH.brokenIgnores j hj) (hH.injection j hj) _ _ hOkReal _ _
        hP hW).2.2⟩

/-- The bridge's assertion half from both tiers, for every tested claim, a
faithful stand-in or not: the real run's pass and a wrong-world assertion
failure show the assertion tells two observations apart. -/
theorem bridge_assertion_both_tiers : BridgeAssertionBothTiers := by
  intro E V O m w probe assert hwf c hc _ j ⟨g, hg⟩ hT hF hV
  have hj := failsIf_clause_declared hwf hc hg
  unfold FastGreen at hF
  have hR := ofTests_real m w (hV.1 j hj)
  cases he : c.evidence with
  | unverifiedSource => simp [Claim.failsIf, he] at hg
  | verifiedTest k fa fs =>
    rw [he] at hF
    obtain ⟨-, hwrong, -⟩ := hF
    have hgs : (j, g) ∈ fs := by simpa [Claim.failsIf, he] using hg
    have hW := ofTests_standIn m w (hwrong _ hgs).1
    rw [hT] at hR hW
    unfold ofProbe at hR hW
    cases h1 : probe (w.eProc c.id) w.vReal with
    | none => simp [h1] at hR
    | some o =>
      cases h2 : probe w.eStandIn (w.standInV g) with
      | none => simp [h2] at hW
      | some o' =>
        simp [h1] at hR; simp [h2] at hW
        exact ⟨o, o', hR, hW⟩

/-- Counterexample world: the stand-in setup is broken and fails every
assertion; healthy setups depend on the subject. -/
def brokenStandInWorld2 : World Nat Nat Nat Nat Setup3F Subject where
  test _ _ e v := match e, v with
    | .broken, _ => .assertFail
    | _, .b => .assertFail
    | _, _ => .pass
  standInV g := if g = 1 then .b else .a
  unreachableV _ := .c
  eStandIn := .broken
  eProc _ := .real
  vReal := .a
  perturbV _ := .b

/-- Q52 b's accepted limit, after Decision 33: without a faithful stand-in, a
claim can be green in both tiers, in a world meeting every honest-world
assumption, while the stand-in setup is broken. -/
theorem no_faithful_leaves_stand_in_setup_unchecked :
    WF noFaithfulModel ∧ Honest notBroken brokenStandInWorld2 nfClaim ∧
    FastGreen (Run.ofTests noFaithfulModel brokenStandInWorld2) nfClaim ∧
    RealTierGreen (Run.ofTests noFaithfulModel brokenStandInWorld2) nfClaim ∧
    ¬ notBroken brokenStandInWorld2.eStandIn := by
  refine ⟨(validate_eq_nil_iff _).mp (by decide), ⟨?_, ?_, ?_⟩, by unfold FastGreen nfClaim; decide,
    by unfold RealTierGreen nfClaim; decide, by decide⟩
  · intro _ _ e he v v'; cases e <;> simp [notBroken] at he; rfl
  · intro _ _ e e' v he he'; cases e <;> cases e' <;> simp [notBroken] at he he' <;> cases v <;> rfl
  · intro _ e v he hp; cases e <;> simp [notBroken] at he
    simp [brokenStandInWorld2, nfClaim, whole] at hp

/-- Decision 33: in an honest world, a well-formed claim with no faithful
stand-in whose test ignores the subject in its process (`brokenStandInWorld`: every
healthy setup passes everything) is green in the fast tier, and its real
run passes; it is real-tier red, and only the in-process run can make it so. -/
theorem in_process_catches_subject_blind :
    WF noFaithfulModel ∧ Honest notBroken brokenStandInWorld nfClaim ∧
    IgnoresSubject (brokenStandInWorld.test nfClaim.id 0) (brokenStandInWorld.eProc nfClaim.id) ∧
    FastGreen (Run.ofTests noFaithfulModel brokenStandInWorld) nfClaim ∧
    (Run.ofTests noFaithfulModel brokenStandInWorld).real nfClaim.id 0 = some .pass ∧
    ¬ RealTierGreen (Run.ofTests noFaithfulModel brokenStandInWorld) nfClaim := by
  refine ⟨(validate_eq_nil_iff _).mp (by decide), ⟨?_, ?_, ?_⟩, fun _ _ => rfl,
    by unfold FastGreen nfClaim; decide, by decide, by unfold RealTierGreen nfClaim; decide⟩
  · intro _ _ e _ v v'; rfl
  · intro _ _ e e' v he he'; cases e <;> cases e' <;> simp [notBroken] at he he' <;> rfl
  · intro _ e v he hp; cases e <;> simp [notBroken] at he
    simp [brokenStandInWorld, nfClaim, whole] at hp

/-- Counterexample world: the claim's process setup is broken (missing
credentials) and that breakage makes the real run give the claimed answer;
the wrong-world stand-in bypasses it and fails the assertion; the unreachable stand-in
errors in every healthy setup. -/
def credWorld : World Nat Nat Nat Nat Setup3F Subject where
  test _ _ e v := match e, v with
    | _, .b => .assertFail
    | .broken, _ => .pass
    | _, .c => .error
    | _, _ => .pass
  standInV g := if g = 1 then .b else .a
  unreachableV _ := .c
  eStandIn := .standIn
  eProc _ := .broken
  vReal := .a
  perturbV _ := .b

/-- Decision 33's limit: green in both tiers, without a faithful stand-in or a
control, with healthy setups interchangeable, while the claim's process
setup is broken. The in-process run shows the test depends on the subject
there (`bridge_in_process` holds), not that the setup is healthy:
`bridge_in_process_healthy`'s premise (broken setups ignore the subject) is
false here, as it is for breakage behind the injection point. -/
theorem in_process_needs_broken_ignores_subject :
    WF noFaithfulModel ∧
    ThroughInjection notBroken (credWorld.test nfClaim.id 0) ∧
    FastGreen (Run.ofTests noFaithfulModel credWorld) nfClaim ∧
    RealTierGreen (Run.ofTests noFaithfulModel credWorld) nfClaim ∧
    ¬ IgnoresSubject (credWorld.test nfClaim.id 0) (credWorld.eProc nfClaim.id) ∧
    ¬ notBroken (credWorld.eProc nfClaim.id) ∧
    ¬ BrokenIgnoresSubject notBroken (credWorld.test nfClaim.id 0) := by
  refine ⟨(validate_eq_nil_iff _).mp (by decide), ?_, by unfold FastGreen nfClaim; decide,
    by unfold RealTierGreen nfClaim; decide, fun h => ?_, by decide, fun h => ?_⟩
  · intro e e' v he he'; cases e <;> cases e' <;> simp [notBroken] at he he' <;> cases v <;> rfl
  · have := h .a .b
    simp [credWorld] at this
  · have := h .broken (by decide) .a .b
    simp [credWorld] at this

/-- The pair both halves rest on: for a wrong-world stand-in listed under clause
`j`, clause `j`'s real pass and its assertion failure against that stand-in,
both in the claim's process setup. -/
theorem in_process_pair {E V : Type} (m : Model Nat Nat Nat Nat) (w : World Nat Nat Nat Nat E V)
    (hwf : WF m) (c : Claim Nat Nat Nat Nat) (hc : c ∈ m.claims)
    (hfa : c.faithful = []) {j g : Nat} (hg : (j, g) ∈ c.failsIf)
    (hV : RealTierGreen (Run.ofTests m w) c) :
    w.test c.id j (w.eProc c.id) w.vReal = .pass ∧
    w.test c.id j (w.eProc c.id) (w.standInV g) = .assertFail := by
  obtain ⟨hR, -, hP, -⟩ := hV
  exact ⟨ofTests_real m w (hR j (failsIf_clause_declared hwf hc hg)),
    ofTests_proc m w (hP hfa _ hg).1 (stand_in_of_failsIf hwf hc hg)⟩

theorem bridge_in_process : BridgeInProcess := by
  intro E V m w hwf c hc _ hfa j ⟨g, hg⟩ hV
  obtain ⟨hR, hW⟩ := in_process_pair m w hwf c hc hfa hg hV
  exact wrong_world_rules_out_subject_blind _ _ _ _ hR hW

theorem bridge_in_process_healthy : BridgeInProcessHealthy := by
  intro E V m w ok hwf c hc _ hfa j ⟨g, hg⟩ hB hV
  obtain ⟨hR, hW⟩ := in_process_pair m w hwf c hc hfa hg hV
  exact pair_shows_setup_healthy ok _ hB _ _ _ hR hW

theorem bridge_assertion_in_process : BridgeAssertionInProcess := by
  intro E V O m w probe assert hwf c hc _ hfa j ⟨g, hg⟩ hT hV
  obtain ⟨hR', hW⟩ := in_process_pair m w hwf c hc hfa hg hV
  rw [hT] at hR' hW
  unfold ofProbe at hR' hW
  cases h1 : probe (w.eProc c.id) w.vReal with
  | none => simp [h1] at hR'
  | some o =>
    cases h2 : probe (w.eProc c.id) (w.standInV g) with
    | none => simp [h2] at hW
    | some o' =>
      simp [h1] at hR'; simp [h2] at hW
      exact ⟨o, o', rfl, hR', g, hg, h2, hW⟩

/-- End to end, control none: with clause `j`'s test sound on healthy
setups, a green claim's clause `j` is true of the real subject, a faithful
stand-in or not. -/
theorem green_none_proves_claim {E V : Type} (m : Model Nat Nat Nat Nat)
    (w : World Nat Nat Nat Nat E V) (ok : E → Prop) (Cl : V → Prop)
    (hwf : WF m) {c} (hc : c ∈ m.claims) (ht : c.isTest = true) (hk : c.control? = none)
    {j : Nat} (hj : j ∈ c.clauses)
    (hH : Honest ok w c) (hS : SoundOn ok Cl (w.test c.id j))
    (hF : FastGreen (Run.ofTests m w) c) (hV : RealTierGreen (Run.ofTests m w) c) :
    Cl w.vReal :=
  hS _ _ (bridge_none_real m w ok hwf c hc ht hk hH hF hV) (ofTests_real m w (hV.1 j hj))

/-! ## Isolation, what it shows -/

/-- `isolation_semantic`: with each clause's test sound on healthy setups,
and broken setups ignoring the subject in clause `k`'s test, a fast-green
claim with a faithful stand-in shows the stand-in setup healthy (the faithful pair
on `k`), so wrong-world stand-in `g` listed under `k` satisfies every other
clause that doesn't need `k`: the wrong world is wrong only in `k`. -/
theorem isolation_semantic {E V : Type} (m : Model Nat Nat Nat Nat)
    (w : World Nat Nat Nat Nat E V) (ok : E → Prop) (Cl : Nat → V → Prop)
    (hwf : WF m) {c} (hc : c ∈ m.claims) (hfa : c.faithful ≠ []) {k g : Nat}
    (hg : (k, g) ∈ c.failsIf) (hB : BrokenIgnoresSubject ok (w.test c.id k))
    (hS : ∀ j ∈ c.clauses, SoundOn ok (Cl j) (w.test c.id j))
    (hF : FastGreen (Run.ofTests m w) c) :
    ok w.eStandIn ∧ ∀ j ∈ c.clauses, j ≠ k → (j, k) ∉ c.needs → Cl j (w.standInV g) := by
  have hk := failsIf_clause_declared hwf hc hg
  obtain ⟨hW, hIso⟩ := isolation_unpacks hF hg
  obtain ⟨f, hf⟩ := List.exists_mem_of_ne_nil _ hfa
  have hP : (Run.ofTests m w).standIn c.id k f = some .pass := by
    unfold FastGreen at hF
    cases he : c.evidence with
    | unverifiedSource => simp [Claim.faithful, he] at hf
    | verifiedTest _ fa _ _ =>
      rw [he] at hF
      exact hF.1 f (by simpa [Claim.faithful, he] using hf) k hk
  have hok := pair_shows_setup_healthy ok _ hB _ _ _ (ofTests_standIn m w hP) (ofTests_standIn m w hW)
  exact ⟨hok, fun j hj hjk hn => hS j hj _ _ hok (ofTests_standIn m w (hIso j hj hjk hn))⟩

/-- `perturbation_in_process`: the real-tier bridge for a perturbation. -/
theorem perturbation_in_process : BridgePerturbation := by
  intro E V m w hwf c hc k p hp hV
  obtain ⟨hW, -⟩ := isolation_unpacks_perturbation hV hp
  obtain ⟨q, hq, hid⟩ := perturbation_of_perturbs hwf hc hp
  have hR := ofTests_real m w (hV.1 k (perturbs_clause_declared hwf hc hp))
  have hP := ofTests_proc_perturbation m w hW (hid ▸ perturbation_not_stand_in hwf hq)
  exact ⟨hR, hP, wrong_world_rules_out_subject_blind _ _ _ _ hR hP⟩

/-! ## The bridge, control half: the counterproof's premises -/


theorem bridge_control {E V I O : Type} [DecidableEq O] (m : Model Nat Nat Nat Nat)
    (w : World Nat Nat Nat Nat E V) (ok : E → Prop) (obs : E → V → I → O)
    (hShared : ∀ e v i i', ¬ ok e → obs e v i = obs e v i')
    {c : Claim Nat Nat Nat Nat} {k : Nat} (hk : c.control? = some k)
    (x x' : I) (claimed allowed : O) (hDiffer : claimed ≠ allowed)
    {j j' : Nat} (hj : j ∈ c.clauses) (hj' : j' ∈ m.clausesOf k)
    (hT : w.test c.id j = claimTest obs x claimed) (hK : w.test k j' = controlTest obs x' allowed)
    (hV : RealTierGreen (Run.ofTests m w) c) : ok (w.eProc c.id) := by
  have h1 := ofTests_real m w (hV.1 j hj)
  have h2 : w.test k j' (w.eProc c.id) w.vReal = .pass := by
    have := hV.2.1 k hk
    simp only [Run.ofTests, Option.some.injEq, whole_pass_iff] at this
    exact this.2 _ (List.mem_map.mpr ⟨j', hj', rfl⟩)
  rw [hT] at h1; rw [hK] at h2
  exact counterproof_rules_out_broken obs ok hShared x x' claimed allowed hDiffer _ _ h1 h2

/-- `bridge_control` from the named shape theorem 4's world has: weakening
`ControlShape` breaks this proof. -/
theorem bridge_control_shape {E V : Type} (m : Model Nat Nat Nat Nat)
    (w : World Nat Nat Nat Nat E V) (ok : E → Prop) {c : Claim Nat Nat Nat Nat} {k : Nat}
    (hk : c.control? = some k) (hS : ControlShape ok m w c k)
    (hV : RealTierGreen (Run.ofTests m w) c) : ok (w.eProc c.id) := by
  obtain ⟨I, obs, x, x', claimed, allowed, hShared, hDiffer, ⟨j, hj, hT⟩, ⟨j', hj', hK⟩⟩ := hS
  exact bridge_control m w ok obs hShared hk x x' claimed allowed hDiffer hj hj' hT hK hV

end Nullius.Model
