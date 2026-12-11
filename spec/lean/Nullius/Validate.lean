import Nullius.Model

/-!
# Theorem 1: the validator reports an error exactly when it holds

Per error, IDs included (`mem_allErrs`), so the M4 fixtures compare what
Rust must match. Then `validate m = [] ↔ WF m`, and with unique IDs
`validate` reports every error (`validate_eq_allErrs`).
-/

namespace Nullius.Model

variable {C F A K : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K]

theorem mem_repeated {X : Type} [DecidableEq X] (l : List X) (x : X) :
    x ∈ repeated l ↔ 2 ≤ l.count x := by
  unfold repeated
  simp only [List.mem_filter, decide_eq_true_eq]
  constructor
  · exact fun h => h.2
  · intro h
    refine ⟨?_, h⟩
    exact List.count_pos_iff.mp (by omega)

theorem mem_dupErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ dupErrs m ↔ (e.rule = .dupClaim ∨ e.rule = .dupWorld ∨ e.rule = .dupUnreachable) ∧
      Violates m e := by
  cases e <;> simp [dupErrs, idDupErrs, Err.rule, Violates, mem_repeated]

theorem mem_controlErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ controlErrs m ↔
      (e.rule = .badControl ∨ e.rule = .controlHasControl ∨ e.rule = .controlAbout) ∧
        Violates m e := by
  cases e <;> simp [controlErrs, Err.rule, Violates, Option.ne_none_iff_isSome] <;> grind

theorem mem_claimErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ claimErrs m ↔
      (e.rule = .noClauses ∨ e.rule = .dupClause ∨ e.rule = .clauseNoWrongWorld ∨
        e.rule = .undeclaredClause ∨ e.rule = .needsCycle ∨ e.rule = .sharedWrongWorld) ∧
        Violates m e := by
  cases e
  -- The first branch closes a case whose rule a mutant dropped.
  case needsCycle i k =>
    first
    | (simp [claimErrs, Err.rule, Violates]; done)
    | (simp [claimErrs, Err.rule, Violates, reachB_iff]
       constructor
       · rintro ⟨c, hc, _, -, hr, rfl, rfl⟩; exact ⟨c, hc, rfl, hr⟩
       · rintro ⟨c, hc, rfl, hr⟩; exact ⟨c, hc, k, hr.needer, hr, rfl, rfl⟩)
  case sharedWrongWorld i g =>
    first
    | (simp [claimErrs, Err.rule, Violates]; done)
    | (simp [claimErrs, Err.rule, Violates]
       constructor
       · rintro ⟨c, hc, ⟨a, b, h1, h2, rfl, rfl⟩ | ⟨a, b, h1, h2, rfl, rfl⟩⟩ <;>
           rcases h2 with ⟨a', b', h2, rfl, hne⟩ | ⟨a', b', h2, rfl, hne⟩ <;>
           exact ⟨c, hc, rfl, a, b', by simp [h1], rfl, a', b', by simp [h2], rfl, hne⟩
       · rintro ⟨c, hc, rfl, a, b, h1 | h1, rfl, a', b', h2 | h2, rfl, hne⟩
         · exact ⟨c, hc, Or.inl ⟨a, b', h1, Or.inl ⟨a', b', h2, rfl, hne⟩, rfl, rfl⟩⟩
         · exact ⟨c, hc, Or.inl ⟨a, b', h1, Or.inr ⟨a', b', h2, rfl, hne⟩, rfl, rfl⟩⟩
         · exact ⟨c, hc, Or.inr ⟨a, b', h1, Or.inl ⟨a', b', h2, rfl, hne⟩, rfl, rfl⟩⟩
         · exact ⟨c, hc, Or.inr ⟨a, b', h1, Or.inr ⟨a', b', h2, rfl, hne⟩, rfl, rfl⟩⟩)
  all_goals simp [claimErrs, Err.rule, Violates, mem_repeated] <;> grind


theorem mem_wrongWorldErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ wrongWorldErrs m ↔
      (e.rule = .missingStandIn ∨ e.rule = .aboutViaFailsIf ∨ e.rule = .bothRoles) ∧
        Violates m e := by
  cases e <;> simp [wrongWorldErrs, Err.rule, Violates] <;> grind

theorem mem_perturbErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ perturbErrs m ↔
      (e.rule = .missingPerturbation ∨ e.rule = .aboutViaPerturb) ∧ Violates m e := by
  cases e <;> simp [perturbErrs, Err.rule, Violates] <;> grind

theorem mem_faithfulErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ faithfulErrs m ↔
      (e.rule = .missingFaithful ∨ e.rule = .aboutViaFaithful ∨
        e.rule = .controlNotFaithful) ∧ Violates m e := by
  cases e <;> simp [faithfulErrs, Err.rule, Violates] <;> grind

theorem mem_unreachableErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ unreachableErrs m ↔ e.rule = .noUnreachable ∧ Violates m e := by
  cases e <;> simp [unreachableErrs, Err.rule, Violates] <;> grind

/-- Theorem 1, rules 2-19. -/
theorem mem_ruleErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ ruleErrs m ↔
      ¬ (e.rule = .dupClaim ∨ e.rule = .dupWorld ∨ e.rule = .dupUnreachable) ∧
        Violates m e := by
  simp only [ruleErrs, List.mem_append, mem_controlErrs, mem_claimErrs, mem_wrongWorldErrs,
    mem_perturbErrs, mem_faithfulErrs, mem_unreachableErrs]

  cases e <;> simp [Err.rule]

/-- Theorem 1: an error is reported exactly when it holds, IDs included. -/
theorem mem_allErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ allErrs m ↔ Violates m e := by
  simp only [allErrs, List.mem_append, mem_dupErrs, mem_ruleErrs]
  cases e <;> simp [Err.rule]

/-- A rule-1a or 1b error: a duplicate claim or world ID. -/
def Err.isIdDup {C F A K : Type} (e : Err C F A K) : Bool :=
  e.rule == .dupClaim || e.rule == .dupWorld

theorem mem_idDupErrs (m : Model C F A K) (e : Err C F A K) :
    e ∈ idDupErrs m ↔ e.isIdDup = true ∧ Violates m e := by
  cases e <;> simp [idDupErrs, Err.isIdDup, Err.rule, Violates, mem_repeated]

/-- Exactly what `validate` reports: with duplicate claim or world IDs, the
rule-1a and 1b errors that hold; otherwise every error that holds. -/
theorem mem_validate (m : Model C F A K) (e : Err C F A K) :
    e ∈ validate m ↔ Violates m e ∧ (e.isIdDup = true ∨ idDupErrs m = []) := by
  unfold validate
  by_cases hd : idDupErrs m = []
  · simp only [hd, ↓reduceIte, mem_allErrs, or_true, and_true]
  · simp only [hd, ↓reduceIte, mem_idDupErrs, or_false]
    exact and_comm

/-- The validator finds nothing exactly when the model is well formed. -/
theorem validate_eq_nil_iff (m : Model C F A K) : validate m = [] ↔ WF m := by
  rw [List.eq_nil_iff_forall_not_mem]
  unfold WF
  constructor
  · intro h e hv
    by_cases hd : idDupErrs m = []
    · exact h e ((mem_validate m e).mpr ⟨hv, Or.inr hd⟩)
    · obtain ⟨e', he'⟩ := List.exists_mem_of_ne_nil _ hd
      have := (mem_idDupErrs m e').mp he'
      exact h e' ((mem_validate m e').mpr ⟨this.2, Or.inl this.1⟩)
  · intro h e he
    exact h e ((mem_validate m e).mp he).1

/-- With unique claim and world IDs, `validate` reports every error. -/
theorem validate_eq_allErrs (m : Model C F A K) (hd : idDupErrs m = []) :
    validate m = allErrs m := by
  simp [validate, hd]

end Nullius.Model
