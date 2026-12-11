/-!
# Tests, setups and outcomes: the definitions mutants change

The definitions the control theorems' statements rest on, the counterexample
types and tests, and the statement of theorem 5. Kept apart from the
theorems (`Nullius.Control`, `Nullius.Transfer`) so a mutant of a definition
can be refuted against this module (`mutants.txt`): the theorems don't build
under the mutant, this module does.
-/

namespace Nullius.Control

/-- The outcome of one run of a claim test. -/
inductive Outcome where
  | pass
  | assertFail
  | error
  deriving DecidableEq, Repr

/-- A claim test: its outcome in a setup `E`, against a subject `V`. -/
abbrev Test (E V : Type) := E → V → Outcome

/-- A test made of a probe (an observation, or none on error) and an
assertion on the observation. -/
def ofProbe {E V O : Type} (probe : E → V → Option O) (assert : O → Bool) :
    Test E V :=
  fun e v => match probe e v with
    | none => .error
    | some o => if assert o then .pass else .assertFail

section General

variable {E V : Type}

/-- On the healthy setups `ok`, the test passes only when the claim holds. -/
def SoundOn (ok : E → Prop) (C : V → Prop) (T : Test E V) : Prop :=
  ∀ e v, ok e → T e v = .pass → C v

/-- Some broken setup produces the passing outcome: the meaning of the flag
that makes a control required. -/
def BrokenCanPass (ok : E → Prop) (T : Test E V) : Prop :=
  ∃ e v, ¬ ok e ∧ T e v = .pass

/-- In setup `e` the test's outcome doesn't depend on the subject. -/
def IgnoresSubject (T : Test E V) (e : E) : Prop :=
  ∀ v v', T e v = T e v'

/-! ## The assumptions of theorem 5 -/

/-- A broken setup's outcome ignores the subject. Broader than Decision 21's
"fails closed" (refuses, errors, answers empty): it also covers a setup
stuck on a stale success, and a broken client that always passes. -/
def BrokenIgnoresSubject (ok : E → Prop) (T : Test E V) : Prop :=
  ∀ e, ¬ ok e → IgnoresSubject T e

/-- Healthy setups are interchangeable: the same subject gives the same
outcome in every healthy setup, the stand-in one and the real one. Q25's one
injection point is part of it (no stand-in-mode branch, no second client);
so is config that differs between healthy setups. -/
def ThroughInjection (ok : E → Prop) (T : Test E V) : Prop :=
  ∀ e e' v, ok e → ok e' → T e v = T e' v

/-! ## The counterproof's test shape (Bernard): claim and control share one
observation of the subject, at different inputs -/

section Counterproof

variable {I O : Type} [DecidableEq O]

/-- The claim test: the claimed input `x` must give `claimed`. -/
def claimTest (obs : E → V → I → O) (x : I) (claimed : O) : Test E V :=
  fun e v => if obs e v x = claimed then .pass else .assertFail

/-- The control: the allowed input `x'` must give `allowed`. -/
def controlTest (obs : E → V → I → O) (x' : I) (allowed : O) : Test E V :=
  fun e v => if obs e v x' = allowed then .pass else .assertFail

end Counterproof

end General

/-- The statement of theorem 5 (`stand_in_runs_transfer`), named so a mutant's
refutation states exactly it. -/
def Transfers : Prop :=
  ∀ {E V : Type} (ok : E → Prop) (T : Test E V),
    BrokenIgnoresSubject ok T → ThroughInjection ok T →
    ∀ (eStandIn eReal : E), ok eReal → ∀ (f w : V),
      T eStandIn f = .pass → T eStandIn w = .assertFail →
      T eReal f = .pass ∧ T eReal w = .assertFail ∧ ¬ IgnoresSubject T eReal

/-! ## Small types for counterexamples -/

/-- Setups: healthy, or broken. -/
inductive Setup where
  | healthy
  | broken
  deriving DecidableEq, Repr

/-- Three subjects. -/
inductive Subject where
  | a
  | b
  | c
  deriving DecidableEq, Repr

/-- Three setups: a healthy stand-in setup, a healthy real one, and a broken
one (the broken stand-in setup of `transfer_needs_broken_ignores_subject`). -/
inductive Setup3F where
  | standIn
  | real
  | broken
  deriving DecidableEq, Repr

/-- Healthy: every setup but the broken one. -/
abbrev notBroken : Setup3F → Prop := fun e => e ≠ .broken

/-- Checks only in the stand-in setup (it branches on stand-in mode, or reaches the
subject another way in the real one); errors when broken. -/
def standInModeOnly : Test Setup3F Subject := fun e v => match e, v with
  | .standIn, .b => .assertFail
  | .broken, _ => .error
  | _, _ => .pass

/-- Goes through the injection point when healthy, but the broken setup's
outcome depends on the subject. -/
def brokenDependsOnSubject : Test Setup3F Subject := fun e v => match e, v with
  | .broken, .b => .assertFail
  | _, _ => .pass

/-- Checks in the stand-in setup, errors in the real one (it reaches the
subject another way there, and that way is down). -/
def realErrors : Test Setup3F Subject := fun e v => match e, v with
  | .standIn, .b => .assertFail
  | .standIn, _ => .pass
  | _, _ => .error

/-- Meets every assumption of theorem 5. -/
def wellBehaved : Test Setup3F Subject := fun e v => match e, v with
  | .broken, _ => .error
  | _, .b => .assertFail
  | _, _ => .pass

end Nullius.Control
