import Nullius.Control

/-!
# Theorem 5: what the stand-in runs say about the real run

The stand-in runs happen in the fast suite and the real run in the real tier
(Q31), so they never share a setup. They carry over to a healthy real setup
under two assumptions, each shown needed by a counterexample that meets
every other hypothesis:

* `BrokenIgnoresSubject`: a broken setup's outcome ignores the subject
  (broader than Decision 21's "fails closed"; it includes a stale success).
  Then the faithful pass and the wrong-world failure prove the stand-in setup
  healthy (`pair_shows_setup_healthy`): the faithful run is the pair's
  positive control, as a theorem.
* `ThroughInjection`: healthy setups are interchangeable, so a healthy
  setup's outcome depends on the subject alone. A test that branches on stand-in
  mode, reaches the subject through a second client (Q25), or reads config
  that differs between the stand-in and real setups breaks it; that stays the
  author's word.

`transfer_hypotheses_meet` shows the assumptions can all hold, with the
stand-in and real setups distinct.

What the stand-in runs never show is that the test tracks the claim:
`checks_do_not_prove_soundness` (theorem 6 of the plan, cut as already
proved there).
-/

namespace Nullius.Control

section General

variable {E V : Type}

/-- The matched pair is the positive control for the stand-in setup: a faithful
pass and a wrong-world assertion failure in one setup prove it healthy, if
a broken setup's outcome ignores the subject. -/
theorem pair_shows_setup_healthy (ok : E → Prop) (T : Test E V)
    (hFC : BrokenIgnoresSubject ok T) (e : E) (f w : V)
    (hPass : T e f = .pass) (hFail : T e w = .assertFail) : ok e :=
  Classical.byContradiction fun hb =>
    wrong_world_rules_out_subject_blind T e f w hPass hFail (hFC e hb)

/-- Theorem 5: the pair in the stand-in setup gives the same outcomes in every
healthy real setup, so the test depends on the subject there too. -/
theorem stand_in_runs_transfer (ok : E → Prop) (T : Test E V)
    (hFC : BrokenIgnoresSubject ok T) (hTI : ThroughInjection ok T)
    (eStandIn eReal : E) (hReal : ok eReal) (f w : V)
    (hPass : T eStandIn f = .pass) (hFail : T eStandIn w = .assertFail) :
    T eReal f = .pass ∧ T eReal w = .assertFail ∧ ¬ IgnoresSubject T eReal := by
  have hF := pair_shows_setup_healthy ok T hFC eStandIn f w hPass hFail
  have h1 : T eReal f = .pass := (hTI eReal eStandIn f hReal hF).trans hPass
  have h2 : T eReal w = .assertFail := (hTI eReal eStandIn w hReal hF).trans hFail
  exact ⟨h1, h2, wrong_world_rules_out_subject_blind T eReal f w h1 h2⟩

end General

/-- The statement, as named in `Nullius.Setup` for the mutants. -/
theorem stand_in_runs_transfer_stated : Transfers := by
  unfold Transfers
  exact @stand_in_runs_transfer

/-- The assumptions can all hold, with the stand-in and real setups distinct. -/
theorem transfer_hypotheses_meet :
    BrokenIgnoresSubject notBroken wellBehaved ∧ ThroughInjection notBroken wellBehaved ∧
      notBroken .standIn ∧ notBroken .real ∧
      wellBehaved .standIn .a = .pass ∧ wellBehaved .standIn .b = .assertFail := by
  refine ⟨?_, ?_, by decide, by decide, rfl, rfl⟩
  · intro e he v v'
    cases e <;> simp [notBroken] at he <;> rfl
  · intro e e' v he he'
    cases e <;> cases e' <;> simp [notBroken] at he he' <;> cases v <;> rfl

/-- `ThroughInjection` is needed: a test that checks only in the stand-in setup
passes the pair, its broken setup ignores the subject, and it is stuck in
the healthy real setup. -/
theorem transfer_needs_injection_only :
    BrokenIgnoresSubject notBroken standInModeOnly ∧ notBroken .real ∧
      standInModeOnly .standIn .a = .pass ∧ standInModeOnly .standIn .b = .assertFail ∧
      IgnoresSubject standInModeOnly .real := by
  refine ⟨?_, by decide, rfl, rfl, ?_⟩
  · intro e he v v'
    cases e <;> simp [notBroken] at he <;> rfl
  · intro v v'; cases v <;> cases v' <;> rfl

/-- `BrokenIgnoresSubject` is needed: a stand-in setup broken in a way that
depends on the subject passes the pair, the test goes through the injection
point, and it is stuck in the healthy real setup. -/
theorem transfer_needs_broken_ignores_subject :
    ThroughInjection notBroken brokenDependsOnSubject ∧ notBroken .real ∧
      brokenDependsOnSubject .broken .a = .pass ∧
      brokenDependsOnSubject .broken .b = .assertFail ∧
      IgnoresSubject brokenDependsOnSubject .real := by
  refine ⟨?_, by decide, rfl, rfl, ?_⟩
  · intro e e' v he he'
    cases e <;> cases e' <;> simp [notBroken] at he he' <;> cases v <;> rfl
  · intro v v'; cases v <;> cases v' <;> rfl

end Nullius.Control
