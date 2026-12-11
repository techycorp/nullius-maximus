import Nullius.Setup

/-!
# What a control is (Q37)

A claim test runs in a setup (the environment: network, credentials, the
substitution path) against a subject. A test is a probe and an assertion:
the probe observes something or errors (a setup error, a panic elsewhere, a
timeout), and the assertion judges the observation. Its outcome is `pass`,
`assertFail` (the assertion said no) or `error` (no observation). A claim is
a property of the subject alone.

Setups are healthy or broken, a parameter `ok` of every theorem. The
intended reading: in a healthy setup the observation comes from the subject;
a broken setup fails closed (network down, credentials missing, an empty
certificate store), so it refuses, errors or answers empty instead of
passing the subject's answer through. A setup stuck on a stale success (a
caching proxy, a replayed recording) also ignores the subject, so the
matched pair rules it out for the stand-in setup (`pair_shows_setup_healthy`);
in the real setup nothing here catches it. The model is deterministic and stateless, and a claim
doesn't depend on account, region or API version.

What this file proves, each with a counterexample for the assumption it
needs:

* **Wrong-world stand-in and faithful run: one matched pair in the stand-in
  setup.** A pass against a faithful stand-in and an assertion failure against a
  wrong-world stand-in, in the same setup, show the assertion tells two
  observations apart (negative control). An `error` instead of the
  assertion failure shows nothing about the assertion, and runs in two
  different setups show nothing at all. The faithful pass is the pair's
  positive control: the stand-in runs happen in the fast suite, where the real
  run doesn't, and without it a wrong-world failure may be the stand-in setup
  being dead. It rules out every breakage of the stand-in setup whose outcome
ignores the subject (`pair_shows_setup_healthy`), not one that depends on it
(`transfer_needs_broken_ignores_subject`). Its
  second value is fidelity, as far as the test is sound.
* **When a control is needed.** For a test sound on healthy setups (an
  assumption, never shown by the checks), a pass proves the claim in every
  setup exactly when no broken setup passes with the claim false. This
  restates the definitions precisely; it is not a discovery. The flag "a
  broken setup can produce this test's pass" over-approximates that
  condition (it drops "with the claim false"): flag off is enough for a
  pass to prove the claim; polarity doesn't enter.
* **The control = Bernard's counterproof,** in the real setup. If a broken
  setup breaks the claimed input and the allowed input alike, a passing
  control in the same setup proves the setup healthy. This half assumes
  more than the flag half: a healthy setup shows the subject's exact
  response for every input.
* **The flag is the author's word.** Unreachable stand-ins at the injection
  point decide it only when they cover what every broken setup observes;
  a broken setup they don't cover (one breaking our own client) stays the
  author's word. Asserting the refusal's own error narrows the flag without
  closing it.

"The flag" is the declaration a claim makes by its `control` field: a
control present means the flag is set, an explicit none that it is unset
(Decision 23).

Background: the archive's what-is-a-control notes.
-/

namespace Nullius.Control

section General

variable {E V : Type}

/-- A faithful pass and a wrong-world assertion failure in the same setup
show the test depends on the subject there. -/
theorem wrong_world_rules_out_subject_blind (T : Test E V) (e : E)
    (faithful wrong : V)
    (hPass : T e faithful = .pass) (hFail : T e wrong = .assertFail) :
    ¬ IgnoresSubject T e := by
  intro h
  have := h faithful wrong
  rw [hPass, hFail] at this
  cases this

/-- With the test as probe and assertion: the same two runs show the
assertion itself tells two observations apart, so it is not vacuous. -/
theorem assertion_discriminates {O : Type} (probe : E → V → Option O)
    (assert : O → Bool) (e : E) (faithful wrong : V)
    (hPass : ofProbe probe assert e faithful = .pass)
    (hFail : ofProbe probe assert e wrong = .assertFail) :
    ∃ o o', assert o = true ∧ assert o' = false := by
  unfold ofProbe at hPass hFail
  cases hf : probe e faithful with
  | none => simp [hf] at hPass
  | some o =>
    cases hw : probe e wrong with
    | none => simp [hw] at hFail
    | some o' =>
      simp [hf] at hPass
      simp [hw] at hFail
      exact ⟨o, o', hPass, hFail⟩

/-- Fidelity: if the test is sound on healthy setups and the stand-in's setup is
healthy, a faithful pass shows the stand-in satisfies the claim. This is the
soundness assumption applied, stated to show what fidelity rests on: one
pass can't certify both the stand-in setup and the stand-in, and soundness itself
is never shown by the checks (`checks_do_not_prove_soundness`). -/
theorem faithful_pass_shows_fidelity (ok : E → Prop) (C : V → Prop)
    (T : Test E V) (hSound : SoundOn ok C T)
    (eStandIn : E) (hOk : ok eStandIn) (standIn : V)
    (hPass : T eStandIn standIn = .pass) : C standIn :=
  hSound eStandIn standIn hOk hPass

/-! ## When a control is needed: the flag -/

/-- For a test sound on healthy setups, a pass proves the claim in every
setup exactly when no broken setup passes with the claim false. -/
theorem pass_proves_claim_iff (ok : E → Prop) (C : V → Prop) (T : Test E V)
    (hSound : SoundOn ok C T) :
    (∀ e v, T e v = .pass → C v) ↔ ¬ ∃ e v, ¬ ok e ∧ T e v = .pass ∧ ¬ C v := by
  constructor
  · rintro h ⟨e, v, _, hPass, hFalse⟩
    exact hFalse (h e v hPass)
  · intro h e v hPass
    by_cases he : ok e
    · exact hSound e v he hPass
    · exact Classical.byContradiction fun hFalse => h ⟨e, v, he, hPass, hFalse⟩

/-- When no broken setup can pass (the flag is off), a sound test's pass
proves the claim: no control is needed. -/
theorem no_control_needed (ok : E → Prop) (C : V → Prop) (T : Test E V)
    (hSound : SoundOn ok C T) (hNoBroken : ¬ BrokenCanPass ok T)
    (e : E) (v : V) (hPass : T e v = .pass) : C v :=
  (pass_proves_claim_iff ok C T hSound).mpr
    (fun ⟨e', v', he', hPass', _⟩ => hNoBroken ⟨e', v', he', hPass'⟩) e v hPass

/-- Asserting the refusal's own error narrows the flag: if no broken setup's
observation satisfies the assertion, no broken setup can pass. All or
nothing: it says nothing when some broken setup produces the asserted error
(`signature_does_not_close`). -/
theorem signature_narrows {O : Type} (ok : E → Prop)
    (probe : E → V → Option O) (assert : O → Bool)
    (hBrokenObs : ∀ e v o, ¬ ok e → probe e v = some o → assert o = false) :
    ¬ BrokenCanPass ok (ofProbe probe assert) := by
  rintro ⟨e, v, he, hPass⟩
  unfold ofProbe at hPass
  cases hp : probe e v with
  | none => simp [hp] at hPass
  | some o => simp [hp, hBrokenObs e v o he hp] at hPass

/-- Unreachable stand-ins rule the flag out, if they cover the broken setups. Unreachable
stand-ins `D` are subjects at the injection point that refuse, error or answer
empty; they run in the stand-in setup `eStandIn`. If every broken setup observes
what some unreachable stand-in in `D` gives there (a fail-closed setup looks like an unreachable
subject), and the test passes against none of them, no broken setup can
pass. -/
theorem unreachable_stand_ins_rule_out_flag (ok : E → Prop) (T : Test E V) (eStandIn : E)
    (D : V → Prop)
    (hCover : ∀ e v, ¬ ok e → ∃ d, D d ∧ T e v = T eStandIn d)
    (hNone : ∀ d, D d → T eStandIn d ≠ .pass) :
    ¬ BrokenCanPass ok T := by
  rintro ⟨e, v, he, hPass⟩
  obtain ⟨d, hd, hSame⟩ := hCover e v he
  exact hNone d hd (hSame ▸ hPass)

/-- Conversely, an unreachable stand-in the test passes against means the flag is
needed, if some broken setup really observes what that unreachable stand-in gives. -/
theorem unreachable_stand_in_pass_needs_flag (ok : E → Prop) (T : Test E V) (eStandIn : E)
    (d : V) (hRealized : ∃ e v, ¬ ok e ∧ T e v = T eStandIn d)
    (hPass : T eStandIn d = .pass) :
    BrokenCanPass ok T := by
  obtain ⟨e, v, he, hSame⟩ := hRealized
  exact ⟨e, v, he, hSame.trans hPass⟩

/-! ## The counterproof (Bernard): the `control` test -/

section Counterproof

variable {I O : Type} [DecidableEq O]

/-- If a broken setup breaks every input alike (its observation doesn't
depend on the input), the claim test and the control both passing in the
same setup prove that setup healthy. -/
theorem counterproof_rules_out_broken
    (obs : E → V → I → O) (ok : E → Prop)
    (hShared : ∀ e v i i', ¬ ok e → obs e v i = obs e v i')
    (x x' : I) (claimed allowed : O) (hDiffer : claimed ≠ allowed)
    (e : E) (v : V)
    (hClaim : claimTest obs x claimed e v = .pass)
    (hControl : controlTest obs x' allowed e v = .pass) :
    ok e := by
  unfold claimTest at hClaim
  unfold controlTest at hControl
  by_cases hx : obs e v x = claimed
  · by_cases hx' : obs e v x' = allowed
    · exact Classical.byContradiction fun he =>
        hDiffer (hx.symm.trans ((hShared e v x x' he).trans hx'))
    · simp [hx'] at hControl
  · simp [hx] at hClaim

/-- So, when healthy setups show the subject's own response, the claimed
response is the subject's. -/
theorem counterproof_sound
    (obs : E → V → I → O) (respond : V → I → O) (ok : E → Prop)
    (hHealthy : ∀ e v i, ok e → obs e v i = respond v i)
    (hShared : ∀ e v i i', ¬ ok e → obs e v i = obs e v i')
    (x x' : I) (claimed allowed : O) (hDiffer : claimed ≠ allowed)
    (e : E) (v : V)
    (hClaim : claimTest obs x claimed e v = .pass)
    (hControl : controlTest obs x' allowed e v = .pass) :
    respond v x = claimed := by
  have he := counterproof_rules_out_broken obs ok hShared x x' claimed allowed
    hDiffer e v hClaim hControl
  unfold claimTest at hClaim
  by_cases hx : obs e v x = claimed
  · rw [← hHealthy e v x he]; exact hx
  · simp [hx] at hClaim

end Counterproof

end General

/-! ## Counterexamples

Each shows a guarantee above fails without its assumption. -/

section Counterexamples

/-- An `error` against the wrong-world stand-in shows nothing about the
assertion: here it accepts every observation, yet the faithful run passes
and the wrong-world run doesn't. -/
theorem error_leaves_assertion_unchecked :
    ∃ (probe : Setup → Subject → Option Unit) (assert : Unit → Bool),
      ofProbe probe assert .healthy .a = .pass ∧
      ofProbe probe assert .healthy .b = .error ∧
      ∀ o, assert o = true := by
  refine ⟨fun _ v => if v = .a then some () else none, fun _ => true,
    rfl, rfl, fun _ => rfl⟩

/-- The faithful pass and the wrong-world failure must share a setup: here
the test ignores the subject in each setup, the faithful stand-in passes in one
and the wrong-world stand-in fails its assertion in the other. -/
theorem wrong_world_needs_same_setup :
    ∃ (T : Test Setup Subject),
      T .healthy .a = .pass ∧ T .broken .b = .assertFail ∧
      IgnoresSubject T .healthy ∧ IgnoresSubject T .broken := by
  refine ⟨fun e _ => match e with
    | .healthy => .pass
    | .broken => .assertFail, rfl, rfl, ?_, ?_⟩ <;> intro v v' <;> rfl

/-- The stand-in runs pass, the real run passes, and the claim is false: a test
that separates the faithful stand-in from the wrong-world stand-in for a reason
other than the claim. No check proves a test sound. This is also why the
plan's theorem 6 (what the stand-in runs show) was cut: with one claim, the
wrong-world stand-in violates exactly that claim, and the test still doesn't
track it, so dropping "violates exactly one claim" (Decision 15) cost
nothing the checks could catch. -/
theorem checks_do_not_prove_soundness :
    ∃ (T : Test Setup Subject) (C : Subject → Prop),
      T .healthy .a = .pass ∧ C .a ∧
      T .healthy .b = .assertFail ∧ ¬ C .b ∧
      T .healthy .c = .pass ∧ ¬ C .c := by
  refine ⟨fun _ v => if v = .b then .assertFail else .pass,
    fun v => v = .a, ?_⟩
  decide

/-- Geocoder answers. -/
inductive Geo where
  | zeroResults
  | ok
  deriving DecidableEq, Repr

/-- A flag left off when a broken setup can pass: "an impossible address
returns ZERO_RESULTS" passes in a broken setup (a stand-in answering
ZERO_RESULTS to everything) against a subject that answers OK. The test is
sound on the healthy setup; only a control or an honest flag catches it. -/
theorem unflagged_broken_setup_passes_false_claim :
    ∃ (T : Test Setup Geo) (C : Geo → Prop),
      SoundOn (fun e => e = .healthy) C T ∧
      BrokenCanPass (fun e => e = .healthy) T ∧
      T .broken .ok = .pass ∧ ¬ C .ok := by
  refine ⟨fun e g => match e with
    | .broken => .pass
    | .healthy => if g = .zeroResults then .pass else .assertFail,
    fun g => g = .zeroResults, ?_, ⟨.broken, .ok, by decide, rfl⟩, rfl, by decide⟩
  intro e g he hPass
  subst he
  cases g
  · rfl
  · cases hPass

/-- Refusal errors. -/
inductive Refusal where
  | unknownIssuer
  | connectionRefused
  deriving DecidableEq, Repr

/-- The signature check doesn't close the gap: the test asserts the exact
error and tells the faithful stand-in (`a`) from the wrong-world stand-in (`b`) in
the healthy setup, yet a broken setup (an empty certificate store)
produces the claimed error itself and passes. -/
theorem signature_does_not_close :
    ∃ (probe : Setup → Subject → Option Refusal) (assert : Refusal → Bool),
      (∀ r, assert r = true ↔ r = .unknownIssuer) ∧
      ofProbe probe assert .healthy .a = .pass ∧
      ofProbe probe assert .healthy .b = .assertFail ∧
      BrokenCanPass (fun e => e = .healthy) (ofProbe probe assert) := by
  refine ⟨fun e v => match e, v with
    | .healthy, .b => some .connectionRefused
    | _, _ => some .unknownIssuer, fun r => r = .unknownIssuer,
    fun r => by cases r <;> simp, rfl, rfl, ⟨.broken, .b, by decide, rfl⟩⟩

/-- Three setups: healthy (also the stand-in setup), one that fails closed like
an unreachable subject, and one that breaks our own client. -/
inductive Setup3 where
  | healthy
  | unreachable
  | clientBroken
  deriving DecidableEq, Repr

/-- Unreachable stand-ins decide the flag only for the broken setups they cover: the
test passes the faithful stand-in (`a`), fails the wrong-world stand-in (`b`) and
the unreachable stand-in (`c`), and fails in the setup that looks like the unreachable stand-in;
yet a setup that breaks our own client passes. -/
theorem unreachable_stand_ins_miss_uncovered_setup :
    ∃ (T : Test Setup3 Subject),
      T .healthy .a = .pass ∧ T .healthy .b = .assertFail ∧
      T .healthy .c = .assertFail ∧ (∀ v, T .unreachable v = T .healthy .c) ∧
      BrokenCanPass (fun e => e = .healthy) T := by
  refine ⟨fun e v => match e, v with
    | .healthy, .a => .pass
    | .clientBroken, _ => .pass
    | _, _ => .assertFail, rfl, rfl, rfl, fun v => ?_,
    ⟨.clientBroken, .a, by decide, rfl⟩⟩
  cases v <;> rfl

/-- Inputs: the claimed case and the allowed case. -/
inductive Input where
  | claimed
  | allowed
  deriving DecidableEq, Repr

/-- Observations. -/
inductive Obs where
  | refused
  | accepted
  deriving DecidableEq, Repr

/-- The counterproof needs breakage shared by both inputs: with every other
hypothesis of `counterproof_sound` met, a setup broken only for the claimed
input passes both tests while the subject accepts. -/
theorem counterproof_needs_shared_breakage :
    ∃ (obs : Setup → Subject → Input → Obs) (respond : Subject → Input → Obs),
      (∀ e v i, e = .healthy → obs e v i = respond v i) ∧
      claimTest obs .claimed .refused .broken .a = .pass ∧
      controlTest obs .allowed .accepted .broken .a = .pass ∧
      respond .a .claimed ≠ .refused := by
  refine ⟨fun e _ i => match e, i with
    | .broken, .claimed => .refused
    | _, _ => .accepted,
    fun _ _ => .accepted, ?_, by decide, by decide, by decide⟩
  intro e v i he
  subst he
  rfl

/-- The control must run in the same setup: here it passes in the healthy
setup while the claim test passes in a broken one that breaks every input
alike, and the subject accepts. -/
theorem control_needs_same_setup :
    ∃ (obs : Setup → Subject → Input → Obs) (respond : Subject → Input → Obs),
      (∀ e v i, e = .healthy → obs e v i = respond v i) ∧
      (∀ v i i', obs .broken v i = obs .broken v i') ∧
      claimTest obs .claimed .refused .broken .a = .pass ∧
      controlTest obs .allowed .accepted .healthy .a = .pass ∧
      respond .a .claimed ≠ .refused := by
  refine ⟨fun e _ _ => match e with
    | .broken => .refused
    | .healthy => .accepted,
    fun _ _ => .accepted, ?_, ?_, by decide, by decide, by decide⟩
  · intro e v i he; subst he; rfl
  · intro v i i'; rfl

end Counterexamples

end Nullius.Control
