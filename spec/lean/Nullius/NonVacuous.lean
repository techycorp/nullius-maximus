import Nullius.Run
import Nullius.Transfer
import Nullius.Rules
import Nullius.Verdict

/-!
# Theorem 4, honest form

Every well-formed model has a world meeting every assumption of the bridge
(`Honest`) in which every claim is green in both tiers, its tests in the
counterproof's shape (`bridge_control`'s premises). Each clause of a claim
gets its own observation (its input is the claim and the clause), and each
wrong world, a stand-in or a perturbation, breaks only the clause it is listed
under, so isolation holds without any `needs` exemption. It uses rules 3 (a
claim isn't its own control, so claimed ≠ allowed), 1a, 1b over stand-ins and
perturbations, 2, 4b, 6, 8, 10, 12, 17 and 18, and shows the bridge's
premises can hold together. Faithful and wrong-world runs share one table
(the same test against the same stand-in is one run), which is what makes rule
8 bite here; one wrong world under two clauses would break isolation, which
is what makes rule 17 bite.
-/

namespace Nullius.Model

open Nullius.Control

/-- The honest world's subjects: the real one, a stand-in, an unreachable stand-in, and a
perturbation's value. -/
inductive HSubject where
  | real
  | standIn (g : Nat)
  | unreachable (a : Nat)
  | pert (p : Nat)
  deriving DecidableEq

/-- The honest observation at input `(i, j)`, claim `i`'s clause `j`: the
real subject answers `i + 1`; a stand-in or perturbation listed under clause `j`
of claim `i` answers `0`, any other `i + 1`; an unreachable stand-in and a broken setup
answer `0`, the same at every input. -/
def honestObs (m : Model Nat Nat Nat Nat) : Setup3F → HSubject → Nat × Nat → Nat
  | .broken, _, _ => 0
  | _, .real, (i, _) => i + 1
  | _, .standIn g, (i, j) =>
    if m.claims.any (fun c => c.id == i && c.failsIf.contains (j, g)) then 0 else i + 1
  | _, .pert p, (i, j) =>
    if m.claims.any (fun c => c.id == i && c.perturbs.contains (j, p)) then 0 else i + 1
  | _, .unreachable _, _ => 0

/-- The honest test of claim `i`'s clause `j`: in the counterproof's shape,
its input must give `i + 1`. -/
def honestTest (m : Model Nat Nat Nat Nat) (i j : Nat) : Test Setup3F HSubject :=
  claimTest (honestObs m) (i, j) (i + 1)

def honestWorld (m : Model Nat Nat Nat Nat) : World Nat Nat Nat Nat Setup3F HSubject where
  test i j := honestTest m i j
  standInV g := .standIn g
  unreachableV a := .unreachable a
  eStandIn := .standIn
  eProc _ := .real
  vReal := .real
  perturbV p := .pert p

/-- A whole run of one outcome repeated over a nonempty list is that outcome. -/
theorem whole_const {X : Type} (l : List X) (hl : l ≠ []) (o : Outcome) :
    whole (l.map fun _ => o) = o := by
  obtain ⟨x, xs, rfl⟩ := List.exists_cons_of_ne_nil hl
  cases o <;> simp [whole, List.all_eq_true]

/-- In a healthy setup the honest test of a claim's clause `j` fails its
assertion against a stand-in exactly when the stand-in is listed under `j`. -/
theorem honest_stand_in {m : Model Nat Nat Nat Nat} (hwf : WF m) {c : Claim Nat Nat Nat Nat}
    (hc : c ∈ m.claims) {e : Setup3F} (he : e ≠ .broken) (j g : Nat) :
    (honestWorld m).test c.id j e (.standIn g) =
      if (j, g) ∈ c.failsIf then .assertFail else .pass := by
  have key : (m.claims.any fun d => d.id == c.id && d.failsIf.contains (j, g)) =
      decide ((j, g) ∈ c.failsIf) := by
    by_cases h : (j, g) ∈ c.failsIf
    · simp only [h, decide_true, List.any_eq_true, Bool.and_eq_true, beq_iff_eq,
        List.contains_iff_mem]
      exact ⟨c, hc, rfl, h⟩
    · simp only [h, decide_false, List.any_eq_false, Bool.and_eq_true, beq_iff_eq,
        List.contains_iff_mem, not_and]
      intro d hd hid hdg
      obtain rfl := claim_unique hwf hd hc hid
      exact h hdg
  cases e <;> simp at he <;>
    · simp only [honestWorld, honestTest, claimTest, honestObs, key]
      by_cases h : (j, g) ∈ c.failsIf <;> simp [h]

/-- The same for a perturbation's value. -/
theorem honest_pert {m : Model Nat Nat Nat Nat} (hwf : WF m) {c : Claim Nat Nat Nat Nat}
    (hc : c ∈ m.claims) {e : Setup3F} (he : e ≠ .broken) (j p : Nat) :
    (honestWorld m).test c.id j e (.pert p) =
      if (j, p) ∈ c.perturbs then .assertFail else .pass := by
  have key : (m.claims.any fun d => d.id == c.id && d.perturbs.contains (j, p)) =
      decide ((j, p) ∈ c.perturbs) := by
    by_cases h : (j, p) ∈ c.perturbs
    · simp only [h, decide_true, List.any_eq_true, Bool.and_eq_true, beq_iff_eq,
        List.contains_iff_mem]
      exact ⟨c, hc, rfl, h⟩
    · simp only [h, decide_false, List.any_eq_false, Bool.and_eq_true, beq_iff_eq,
        List.contains_iff_mem, not_and]
      intro d hd hid hdp
      obtain rfl := claim_unique hwf hd hc hid
      exact h hdp
  cases e <;> simp at he <;>
    · simp only [honestWorld, honestTest, claimTest, honestObs, key]
      by_cases h : (j, p) ∈ c.perturbs <;> simp [h]

/-- In the honest world a wrong world listed under clause `k`, its row read
by `row`, meets isolation: rule 17 keeps it out of every other clause. -/
theorem honest_isolated {m : Model Nat Nat Nat Nat} (hwf : WF m) {c : Claim Nat Nat Nat Nat}
    (hc : c ∈ m.claims) {k g : Nat} (hk : (k, g) ∈ c.failsIf ++ c.perturbs)
    (row : Nat → Option Outcome)
    (hrow : ∀ j, row j = some (if (j, g) ∈ c.failsIf ++ c.perturbs then .assertFail else .pass)) :
    Isolated c k row := by
  refine ⟨by simp [hrow, hk], fun j _ hjk _ => ?_⟩
  have : (j, g) ∉ c.failsIf ++ c.perturbs := fun h =>
    hjk (wrong_world_serves_one_clause hwf hc h hk)
  simp [hrow, this]

theorem nonVacuous : NonVacuous := by
  intro m hwf
  refine ⟨_, _, notBroken, honestWorld m, ⟨.broken, by simp [notBroken]⟩,
    by simp [honestWorld, notBroken], fun _ => by simp [honestWorld, notBroken], ?_⟩
  intro c hc
  have hne := claim_has_clause hwf hc
  have hcl := clausesOf_eq hwf hc
  -- A stand-in of a claim is never among its perturbations, and conversely (rule 1b).
  have standInRow : ∀ {j g : Nat} (e : Setup3F), e ≠ .broken → (∃ f ∈ m.standIns, f.id = g) →
      (honestWorld m).test c.id j e (.standIn g) =
        if (j, g) ∈ c.failsIf ++ c.perturbs then .assertFail else .pass := by
    intro j g e he hg
    have hp : (j, g) ∉ c.perturbs := fun h => by
      obtain ⟨p, hp, rfl⟩ := perturbation_of_perturbs hwf hc h
      exact perturbation_not_stand_in hwf hp hg
    rw [honest_stand_in hwf hc he]; simp [hp]
  have pertRow : ∀ {j p : Nat} (e : Setup3F), e ≠ .broken → (∃ f ∈ m.perturbations, f.id = p) →
      (honestWorld m).test c.id j e (.pert p) =
        if (j, p) ∈ c.failsIf ++ c.perturbs then .assertFail else .pass := by
    intro j p e he hp
    have hf : (j, p) ∉ c.failsIf := fun h => by
      obtain ⟨q, hq, rfl⟩ := hp
      exact perturbation_not_stand_in hwf hq (stand_in_of_failsIf hwf hc h)
    rw [honest_pert hwf hc he]; simp [hf]
  refine ⟨⟨?_, ?_, ?_⟩, ?_, ?_, ?_⟩
  · intro _ _ e he v v'; cases e <;> simp [notBroken] at he; rfl
  · intro _ _ e e' v he he'
    cases e <;> cases e' <;> simp [notBroken] at he he' <;> first | rfl | (cases v <;> rfl)
  · intro _ e v he hp; cases e <;> simp [notBroken] at he
    have : (fun j => (honestWorld m).test c.id j Setup3F.broken v) = fun _ => Outcome.assertFail := by
      funext j; simp [honestWorld, honestTest, claimTest, honestObs]
    rw [this, whole_const _ hne] at hp
    cases hp
  · intro k hk
    obtain ⟨d, hd, rfl, -, -, -⟩ := control_is_tested_claim hwf hc hk
    have hne' : c.id ≠ d.id := fun h => hwf (.controlHasControl c.id d.id)
      ⟨c, hc, rfl, hk, c, hc, h, by simp [hk]⟩
    obtain ⟨j, hj⟩ := List.exists_mem_of_ne_nil _ hne
    obtain ⟨j', hj'⟩ := List.exists_mem_of_ne_nil _ (claim_has_clause hwf hd)
    exact ⟨Nat × Nat, honestObs m, (c.id, j), (d.id, j'), c.id + 1, d.id + 1,
      fun e v i i' he => by cases e <;> simp [notBroken] at he; rfl, by omega,
      ⟨j, hj, rfl⟩, ⟨j', (clausesOf_eq hwf hd).symm ▸ hj', rfl⟩⟩
  · unfold FastGreen
    cases hev : c.evidence with
    | unverifiedSource => trivial
    | verifiedTest k fa fs ps =>
      have ht : c.isTest = true := by simp [Claim.isTest, hev]
      have hfs : c.failsIf = fs := by simp [Claim.failsIf, hev]
      have hfa : c.faithful = fa := by simp [Claim.faithful, hev]
      refine ⟨?_, ?_, ?_⟩
      · intro g hg j _
        obtain ⟨f, hf, rfl⟩ := stand_in_of_faithful hwf hc (hfa ▸ hg)
        have hfr : m.standIns.any (·.id == f.id) = true := by simpa using ⟨f, hf, rfl⟩
        simp only [Run.ofTests, hfr, ↓reduceIte]
        rw [show (honestWorld m).standInV f.id = .standIn f.id from rfl,
          honest_stand_in hwf hc (by simp [honestWorld]) j f.id]
        simp [faithful_differs_from_wrong_world hwf hc (hfa ▸ hg) j]
      · intro p hp
        have hp' : p ∈ c.failsIf := hfs ▸ hp
        obtain ⟨f, hf, hid⟩ := stand_in_of_failsIf hwf hc hp'
        have hfr : m.standIns.any (·.id == p.2) = true := by simpa using ⟨f, hf, hid⟩
        refine honest_isolated hwf hc (k := p.1) (g := p.2) (by simp [hp']) _ fun j => ?_
        simp only [Run.ofTests, hfr, ↓reduceIte]
        rw [show (honestWorld m).standInV p.2 = .standIn p.2 from rfl,
          standInRow _ (by simp [honestWorld]) ⟨f, hf, hid⟩]
      · intro _
        have hs : c.about ∈ m.unreachable := Classical.byContradiction fun hn =>
          hwf (.noUnreachable c.about) ⟨⟨c, hc, ht, rfl⟩, hn⟩
        have : (fun j => (honestWorld m).test c.id j (honestWorld m).eStandIn
            ((honestWorld m).unreachableV c.about)) = fun _ => Outcome.assertFail := by
          funext j; simp [honestWorld, honestTest, claimTest, honestObs]
        simp only [Run.ofTests, hs, ↓reduceIte, hcl, this, whole_const _ hne]
        simp
  · refine ⟨fun j _ => by simp [Run.ofTests, honestWorld, honestTest, claimTest, honestObs],
      fun k hk => ?_, fun _ p hp => ?_, fun p hp => ?_⟩
    · obtain ⟨d, hd, rfl, -, -, -⟩ := control_is_tested_claim hwf hc hk
      have : (fun j => (honestWorld m).test d.id j ((honestWorld m).eProc c.id)
          (honestWorld m).vReal) = fun _ => Outcome.pass := by
        funext j; simp [honestWorld, honestTest, claimTest, honestObs]
      simp only [Run.ofTests, clausesOf_eq hwf hd, this, whole_const _ (claim_has_clause hwf hd)]
    · obtain ⟨f, hf, hid⟩ := stand_in_of_failsIf hwf hc hp
      have hfr : m.standIns.any (·.id == p.2) = true := by simpa using ⟨f, hf, hid⟩
      refine honest_isolated hwf hc (k := p.1) (g := p.2) (by simp [hp]) _ fun j => ?_
      simp only [Run.ofTests, hfr, ↓reduceIte]
      rw [show (honestWorld m).standInV p.2 = .standIn p.2 from rfl,
        show (honestWorld m).eProc c.id = .real from rfl, standInRow _ (by decide) ⟨f, hf, hid⟩]
    · obtain ⟨q, hq, hid⟩ := perturbation_of_perturbs hwf hc hp
      have hnf : ¬ ∃ f ∈ m.standIns, f.id = p.2 := hid ▸ perturbation_not_stand_in hwf hq
      have hfr : m.standIns.any (·.id == p.2) = false := by simpa using hnf
      have hpr : m.perturbations.any (·.id == p.2) = true := by simpa using ⟨q, hq, hid⟩
      refine honest_isolated hwf hc (k := p.1) (g := p.2) (by simp [hp]) _ fun j => ?_
      simp only [Run.ofTests, hfr, hpr, Bool.false_eq_true, ↓reduceIte]
      rw [show (honestWorld m).perturbV p.2 = .pert p.2 from rfl,
        show (honestWorld m).eProc c.id = .real from rfl, pertRow _ (by decide) ⟨q, hq, hid⟩]

end Nullius.Model
