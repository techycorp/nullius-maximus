import Nullius.Validate

/-!
# The rules mean what the decisions say

* Derived theorems, each a sentence of the decisions proved from `WF`:
  `control_is_tested_claim` (Decision 23's inference, from rules 2, 3 and
  11), `clause_has_wrong_world` (Decision 13, per clause: a wrong-world
  stand-in or a perturbation) and `faithful_differs_from_wrong_world` (Q36),
  `linked_stand_ins_share_about` (Decision 18), `about_has_claim_without_control`
  (rule 10 is never a dead requirement), `wrong_world_of_control_is_not_faithful`
  (part of Q41's third hole, closed by rules 8 and 9), `claim_has_clause`,
  `failsIf_clause_declared`, `perturbs_clause_declared` and
  `needs_clauses_declared` (Decision 37, rules 12 and 13),
  `perturbation_not_stand_in` (rule 1b), `wrong_world_serves_one_clause` (rule
  17), and `root_clause_exists` (rule 16: acyclic `needs` has a clause no
  other clause needs).

* `base_wf`: one model with every shape the decisions allow is well formed,
  claims without a faithful stand-in included (Q52 b).
* Theorem 2 (`all_live`): each rule can be broken alone, by one edit of
  `base`.
-/

namespace Nullius.Model

section Derived

variable {C F A K : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K]

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
theorem isTest_of_control {c : Claim C F A K} {k : C} (h : c.control? = some k) :
    c.isTest = true := by
  unfold Claim.control? at h
  unfold Claim.isTest
  split at h <;> simp_all

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
theorem isTest_of_faithful {c : Claim C F A K} {g : F} (h : g ∈ c.faithful) :
    c.isTest = true := by
  unfold Claim.faithful at h
  unfold Claim.isTest
  split at h <;> simp_all

theorem stand_in_of_faithful {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) {g : F} (hg : g ∈ c.faithful) : ∃ f ∈ m.standIns, f.id = g :=
  Classical.byContradiction fun hn => hwf (.missingFaithful c.id g) ⟨c, hc, rfl, hg, hn⟩

/-- Rule 4b: a wrong-world stand-in is a stand-in of the model. -/
theorem stand_in_of_failsIf {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) {j : K} {g : F} (hg : (j, g) ∈ c.failsIf) : ∃ f ∈ m.standIns, f.id = g :=
  Classical.byContradiction fun hn => hwf (.missingStandIn c.id g) ⟨c, hc, rfl, ⟨_, hg, rfl⟩, hn⟩

/-- Rule 18: a perturbation a claim names is a perturbation of the model. -/
theorem perturbation_of_perturbs {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) {j : K} {g : F} (hg : (j, g) ∈ c.perturbs) :
    ∃ f ∈ m.perturbations, f.id = g :=
  Classical.byContradiction fun hn =>
    hwf (.missingPerturbation c.id g) ⟨c, hc, rfl, ⟨_, hg, rfl⟩, hn⟩

omit [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- Two different members with the same ID count twice. -/

theorem two_le_count_id {l : List (Claim C F A K)} {a b : Claim C F A K}
    (ha : a ∈ l) (hb : b ∈ l) (hab : a ≠ b) (hid : a.id = b.id) :
    2 ≤ (l.map (·.id)).count a.id := by
  induction l with
  | nil => simp at ha
  | cons x xs ih =>
    rw [List.map_cons, List.count_cons]
    simp only [List.mem_cons] at ha hb
    rcases ha with rfl | ha <;> rcases hb with rfl | hb
    · exact absurd rfl hab
    · have : 1 ≤ (xs.map (·.id)).count a.id :=
        List.count_pos_iff.mpr (List.mem_map.mpr ⟨b, hb, hid.symm⟩)
      have h1 : (a.id == a.id) = true := by simp
      simp only [h1, ↓reduceIte]; omega
    · have : 1 ≤ (xs.map (·.id)).count a.id :=
        List.count_pos_iff.mpr (List.mem_map.mpr ⟨a, ha, rfl⟩)
      have h1 : (b.id == a.id) = true := by simp [hid]
      simp only [h1, ↓reduceIte]; omega
    · have := ih ha hb; split <;> omega

/-- In a well-formed model a claim ID names one claim. -/
theorem claim_unique {m : Model C F A K} (hwf : WF m) {a b : Claim C F A K}
    (ha : a ∈ m.claims) (hb : b ∈ m.claims) (hid : a.id = b.id) : a = b :=
  Classical.byContradiction fun hab =>
    hwf (.dupClaim a.id) (two_le_count_id ha hb hab hid)

/-- Decision 23: a control is an existing tested claim, with no control of
its own and the claim's `about`. -/
theorem control_is_tested_claim {m : Model C F A K} (hwf : WF m)
    {c : Claim C F A K} (hc : c ∈ m.claims) {k : C} (hk : c.control? = some k) :
    ∃ d ∈ m.claims, d.id = k ∧ d.isTest = true ∧ d.control? = none ∧
      d.about = c.about := by
  obtain ⟨d, hd, hdk, hdt⟩ : ∃ d ∈ m.claims, d.id = k ∧ d.isTest = true :=
    Classical.byContradiction fun hn =>
      hwf (.badControl c.id k) ⟨c, hc, rfl, hk, Or.inr hn⟩
  have hdc : d.control? = none :=
    Classical.byContradiction fun hn =>
      hwf (.controlHasControl c.id k) ⟨c, hc, rfl, hk, d, hd, hdk, hn⟩
  have hda : d.about = c.about :=
    Classical.byContradiction fun hn =>
      hwf (.controlAbout c.id k) ⟨c, hc, rfl, hk, d, hd, hdk, hn⟩
  exact ⟨d, hd, hdk, hdt, hdc, hda⟩

/-- Decision 13, per clause (Decision 37): every clause of a tested claim
has a wrong world, a wrong-world stand-in with the claim's `about` that is not
among its faithful stand-ins, or a perturbation with the claim's `about`. -/
theorem clause_has_wrong_world {m : Model C F A K} (hwf : WF m)
    {c : Claim C F A K} (hc : c ∈ m.claims) (ht : c.isTest = true) {k : K}
    (hk : k ∈ c.clauses) :
    (∃ g ∈ m.standIns, (k, g.id) ∈ c.failsIf ∧ g.id ∉ c.faithful ∧ g.about = c.about) ∨
      (∃ p ∈ m.perturbations, (k, p.id) ∈ c.perturbs ∧ p.about = c.about) := by
  by_cases hf : ∃ q ∈ c.failsIf, q.1 = k
  · obtain ⟨⟨j, gid⟩, hq, rfl⟩ := hf
    have hp : ∃ p ∈ c.failsIf, p.2 = gid := ⟨_, hq, rfl⟩
    obtain ⟨g, hg, rfl⟩ : ∃ g ∈ m.standIns, g.id = gid :=
      Classical.byContradiction fun hn => hwf (.missingStandIn c.id gid) ⟨c, hc, rfl, hp, hn⟩
    refine Or.inl ⟨g, hg, hq, fun hin => hwf (.bothRoles g.id c.id) ⟨c, hc, rfl, hp, hin⟩, ?_⟩
    exact Classical.byContradiction fun hn =>
      hwf (.aboutViaFailsIf c.id g.id) ⟨c, hc, rfl, hp, g, hg, rfl, hn⟩
  · by_cases hq : ∃ q ∈ c.perturbs, q.1 = k
    · obtain ⟨⟨j, pid⟩, hq, rfl⟩ := hq
      have hp : ∃ p ∈ c.perturbs, p.2 = pid := ⟨_, hq, rfl⟩
      obtain ⟨p, hp', rfl⟩ : ∃ p ∈ m.perturbations, p.id = pid :=
        Classical.byContradiction fun hn =>
          hwf (.missingPerturbation c.id pid) ⟨c, hc, rfl, hp, hn⟩
      refine Or.inr ⟨p, hp', hq, ?_⟩
      exact Classical.byContradiction fun hn =>
        hwf (.aboutViaPerturb c.id p.id) ⟨c, hc, rfl, hp, p, hp', rfl, hn⟩
    · exact absurd ⟨c, hc, rfl, ht, hk, hf, hq⟩ (hwf (.clauseNoWrongWorld c.id k))

/-- Writer's call 6: in a well-formed model a perturbation's ID is no
stand-in's (rule 1b spans both lists). -/
theorem perturbation_not_stand_in {m : Model C F A K} (hwf : WF m) {p : WorldDecl C F A}
    (hp : p ∈ m.perturbations) : ¬ ∃ f ∈ m.standIns, f.id = p.id := by
  rintro ⟨f, hf, hid⟩
  apply hwf (.dupWorld p.id)
  show 2 ≤ ((m.standIns ++ m.perturbations).map (·.id)).count p.id
  rw [List.map_append, List.count_append]
  have h1 : 1 ≤ (m.standIns.map (·.id)).count p.id :=
    List.count_pos_iff.mpr (List.mem_map.mpr ⟨f, hf, hid⟩)
  have h2 : 1 ≤ (m.perturbations.map (·.id)).count p.id :=
    List.count_pos_iff.mpr (List.mem_map.mpr ⟨p, hp, rfl⟩)
  omega

/-- Writer's call 3: a wrong world, a stand-in or a perturbation, serves one
clause of a claim. -/
theorem wrong_world_serves_one_clause {m : Model C F A K} (hwf : WF m)
    {c : Claim C F A K} (hc : c ∈ m.claims) {j k : K} {g : F}
    (hj : (j, g) ∈ c.failsIf ++ c.perturbs) (hk : (k, g) ∈ c.failsIf ++ c.perturbs) :
    j = k :=
  Classical.byContradiction fun hne =>
    hwf (.sharedWrongWorld c.id g) ⟨c, hc, rfl, _, hk, rfl, _, hj, rfl, hne⟩


/-- Q36: no stand-in is both faithful and wrong-world for one claim, under any
clause. -/
theorem faithful_differs_from_wrong_world {m : Model C F A K} (hwf : WF m)
    {c : Claim C F A K} (hc : c ∈ m.claims) {g : F} (hg : g ∈ c.faithful) (j : K) :
    (j, g) ∉ c.failsIf :=
  fun hs => hwf (.bothRoles g c.id) ⟨c, hc, rfl, ⟨_, hs, rfl⟩, hg⟩

/-- Decision 18: every stand-in linked to a claim, through its `faithful` or its
`failsIf`, has the claim's `about` (each one, not only some). -/
theorem linked_stand_ins_share_about {m : Model C F A K} (hwf : WF m)
    {c : Claim C F A K} (hc : c ∈ m.claims) :
    (∀ f ∈ m.standIns, f.id ∈ c.faithful → f.about = c.about) ∧
    (∀ f ∈ m.standIns, ∀ j, (j, f.id) ∈ c.failsIf → f.about = c.about) := by
  constructor
  · intro f hf hg
    exact Classical.byContradiction fun hn =>
      hwf (.aboutViaFaithful c.id f.id) ⟨c, hc, rfl, hg, f, hf, rfl, hn⟩
  · intro f hf j hg
    exact Classical.byContradiction fun hn =>
      hwf (.aboutViaFailsIf c.id f.id) ⟨c, hc, rfl, ⟨_, hg, rfl⟩, f, hf, rfl, hn⟩

/-- Decision 37: every claim, tested or source, has a clause. -/
theorem claim_has_clause {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) : c.clauses ≠ [] :=
  fun h => hwf (.noClauses c.id) ⟨c, hc, rfl, h⟩

/-- Decision 37: each wrong-world stand-in is listed under a clause the claim
declares. -/
theorem failsIf_clause_declared {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) {j : K} {g : F} (h : (j, g) ∈ c.failsIf) : j ∈ c.clauses :=
  Classical.byContradiction fun hn =>
    hwf (.undeclaredClause c.id j) ⟨c, hc, rfl, Or.inl ⟨_, h, rfl⟩, hn⟩

/-- Decision 37: each perturbation is listed under a clause the claim
declares. -/
theorem perturbs_clause_declared {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) {j : K} {g : F} (h : (j, g) ∈ c.perturbs) : j ∈ c.clauses :=
  Classical.byContradiction fun hn =>
    hwf (.undeclaredClause c.id j) ⟨c, hc, rfl, Or.inr (Or.inl ⟨_, h, rfl⟩), hn⟩

/-- Decision 37: both sides of each `needs` entry are declared clauses. -/
theorem needs_clauses_declared {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) {j k : K} (h : (j, k) ∈ c.needs) : j ∈ c.clauses ∧ k ∈ c.clauses :=
  ⟨Classical.byContradiction fun hn =>
    hwf (.undeclaredClause c.id j) ⟨c, hc, rfl, Or.inr (Or.inr (Or.inl ⟨_, h, rfl⟩)), hn⟩,
   Classical.byContradiction fun hn =>
    hwf (.undeclaredClause c.id k) ⟨c, hc, rfl, Or.inr (Or.inr (Or.inr ⟨_, h, rfl⟩)), hn⟩⟩

/-! ### Acyclic `needs` has a root (writer's call 3) -/

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
theorem Reaches.mono {n : List (K × K)} {s t : Nat} {j k : K} (h : Reaches n s j k)
    (hst : s ≤ t) : Reaches n t j k := by
  induction s generalizing j t with
  | zero => exact absurd h id
  | succ s ih =>
    obtain ⟨t, rfl⟩ : ∃ t', t = t' + 1 := ⟨t - 1, by omega⟩
    obtain ⟨p, hp, hj, hk⟩ := h
    exact ⟨p, hp, hj, hk.imp id fun h => ih h (by omega)⟩

/-- Consecutive elements of a list, each needing the next. -/
def Linked (n : List (K × K)) : List K → Prop
  | a :: b :: rest => (a, b) ∈ n ∧ Linked n (b :: rest)
  | _ => True

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
theorem reaches_of_linked {n : List (K × K)} {a y : K} {w : List K}
    (hl : Linked n (a :: w)) (hy : y ∈ w) : Reaches n w.length a y := by
  induction w generalizing a with
  | nil => simp at hy
  | cons b w ih =>
    obtain ⟨hab, hl⟩ := hl
    simp only [List.mem_cons] at hy
    rcases hy with rfl | hy
    · exact ⟨(a, y), hab, rfl, Or.inl rfl⟩
    · exact ⟨(a, b), hab, rfl, Or.inr (ih hl hy)⟩

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- A linked list with a repeat holds a cycle within its length less one. -/
theorem cycle_of_not_nodup {n : List (K × K)} {w : List K} (hl : Linked n w)
    (hd : ¬ w.Nodup) : ∃ x, Reaches n (w.length - 1) x x := by
  induction w with
  | nil => exact absurd List.nodup_nil hd
  | cons a w ih =>
    by_cases ha : a ∈ w
    · exact ⟨a, by simpa using reaches_of_linked hl ha⟩
    · have hd' : ¬ w.Nodup := fun h => hd (List.nodup_cons.mpr ⟨ha, h⟩)
      have hl' : Linked n w := by
        cases w with
        | nil => trivial
        | cons b w => exact hl.2
      obtain ⟨x, hx⟩ := ih hl' hd'
      exact ⟨x, hx.mono (by simp)⟩

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] in
/-- Pigeonhole: a list without repeats, drawn from `s`, is no longer than
`s`. -/
theorem length_le_of_nodup {w s : List K} (hd : w.Nodup) (hs : ∀ x ∈ w, x ∈ s) :
    w.length ≤ s.length := by
  induction w generalizing s with
  | nil => simp
  | cons a w ih =>
    obtain ⟨ha, hd⟩ := List.nodup_cons.mp hd
    have has : a ∈ s := hs a (by simp)
    have := ih hd (s := s.erase a) fun x hx =>
      (List.mem_erase_of_ne (by rintro rfl; exact ha hx)).mpr (hs x (by simp [hx]))
    rw [List.length_erase_of_mem has] at this
    have : 0 < s.length := List.length_pos_of_mem has
    simp only [List.length_cons]; omega

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K] in
/-- If every member of `s` is needed by a member of `s`, linked lists drawn
from `s` come in every length. -/
theorem long_linked {n : List (K × K)} {s : List K} (hs : ∀ k ∈ s, ∃ j ∈ s, (j, k) ∈ n)
    {k₀ : K} (hk : k₀ ∈ s) (len : Nat) :
    ∃ w, w.length = len + 1 ∧ Linked n w ∧ ∀ x ∈ w, x ∈ s := by
  induction len with
  | zero => exact ⟨[k₀], rfl, trivial, by simpa using hk⟩
  | succ len ih =>
    obtain ⟨w, hlen, hl, hw⟩ := ih
    obtain ⟨a, w', rfl⟩ := List.exists_cons_of_ne_nil (List.ne_nil_of_length_eq_add_one hlen)
    obtain ⟨j, hj, hja⟩ := hs a (hw a (by simp))
    refine ⟨j :: a :: w', by simp_all, ⟨hja, hl⟩, ?_⟩
    intro x hx
    simp only [List.mem_cons] at hx
    rcases hx with rfl | hx
    · exact hj
    · exact hw x (by simpa using hx)

/-- Writer's call 3: in a well-formed model every claim has a root clause,
one no clause needs (`needs` is acyclic, rule 16). -/
theorem root_clause_exists {m : Model C F A K} (hwf : WF m) {c : Claim C F A K}
    (hc : c ∈ m.claims) : ∃ k ∈ c.clauses, ∀ j ∈ c.clauses, (j, k) ∉ c.needs := by
  refine Classical.byContradiction fun hno => ?_
  have hs : ∀ k ∈ c.clauses, ∃ j ∈ c.clauses, (j, k) ∈ c.needs := fun k hk =>
    Classical.byContradiction fun hk' => hno ⟨k, hk, fun j hj hn => hk' ⟨j, hj, hn⟩⟩
  obtain ⟨k₀, hk₀⟩ := List.exists_mem_of_ne_nil _ (claim_has_clause hwf hc)
  obtain ⟨w, hlen, hl, hw⟩ := long_linked hs hk₀ c.clauses.length
  by_cases hd : w.Nodup
  · have := length_le_of_nodup hd hw
    omega
  · obtain ⟨x, hx⟩ := cycle_of_not_nodup hl hd
    rw [hlen, Nat.add_sub_cancel] at hx
    exact hwf (.needsCycle c.id x) ⟨c, hc, rfl, hx⟩


/-- Rule 10 is never a dead requirement: every `about` with a tested claim
has an unreachable stand-in and a tested claim whose control is none, the claim the unreachable
run checks (Decision 24). -/
theorem about_has_claim_without_control {m : Model C F A K} (hwf : WF m)
    {c : Claim C F A K} (hc : c ∈ m.claims) (ht : c.isTest = true) :
    c.about ∈ m.unreachable ∧
      ∃ d ∈ m.claims, d.isTest = true ∧ d.control? = none ∧ d.about = c.about := by
  refine ⟨Classical.byContradiction fun hn =>
    hwf (.noUnreachable c.about) ⟨⟨c, hc, ht, rfl⟩, hn⟩, ?_⟩
  cases hk : c.control? with
  | none => exact ⟨c, hc, ht, hk, rfl⟩
  | some k =>
    obtain ⟨d, hd, _, hdt, hdc, hda⟩ := control_is_tested_claim hwf hc hk
    exact ⟨d, hd, hdt, hdc, hda⟩

/-- Part of Q41's third hole, in the model: a stand-in declared wrong-world for
a control can't be a faithful stand-in of a claim that uses that control. A
stand-in that refuses everything but is in nobody's `failsIf` is caught at run
time instead (M3): rule 9 makes the control name it as faithful, and it
fails the control's faithful run. -/
theorem wrong_world_of_control_is_not_faithful {m : Model C F A K} (hwf : WF m)
    {c d : Claim C F A K} (hc : c ∈ m.claims) (hd : d ∈ m.claims)
    (hk : c.control? = some d.id) {j : K} {g : F} (hgd : (j, g) ∈ d.failsIf) : g ∉ c.faithful := by
  intro hg
  obtain ⟨d', hd', hid, hdg⟩ : ∃ d' ∈ m.claims, d'.id = d.id ∧ g ∈ d'.faithful :=
    Classical.byContradiction fun hn =>
      hwf (.controlNotFaithful g c.id d.id) ⟨c, hc, rfl, hk, hg, hn⟩
  obtain rfl := claim_unique hwf hd' hd hid
  exact hwf (.bothRoles g d'.id) ⟨d', hd', rfl, ⟨_, hgd, rfl⟩, hdg⟩

end Derived

/-! ## Every allowed shape is well formed -/

/-- Shorthand for examples: a tested claim with one clause, `0`, under which
each wrong-world stand-in in `fs` is listed (the wrapper's implicit clause). -/
def tested (i a : Nat) (k : Option Nat) (fa fs : List Nat) : Claim Nat Nat Nat Nat :=
  ⟨i, a, [0], [], .verifiedTest k fa (fs.map ((0 : Nat), ·)) []⟩

/-- Every shape the decisions allow, in one model:
* claim 0 has control 1; claim 4 shares that control;
* claim 1 is the control (control none);
* claim 2 is a source claim in `about` 1, with no stand-in and no unreachable stand-in;
* claim 3 is tested with no control, and names three wrong-world stand-ins,
  one twice;
* claim 5 is a tested claim in a second `about`, 2;
* stand-in 0 is faithful for claims 0, 1, 3 and 4, and claim 4 names it
  twice;
* stand-in 1 is wrong-world for claims 0 and 4, and faithful for claim 3 and
  for their control, claim 1;
* stand-ins 2 and 5 are wrong-world only; stand-ins 6 and 7 serve `about` 2;
* stand-in 8 has no links;
* claim 6 is tested with no control and no faithful stand-in (Q52 b), names
  two wrong-world stand-ins, one twice, and is the control of claim 7, which
  has no faithful stand-in either;
* claim 8 has two clauses, clause 1 needing clause 0, a wrong-world stand-in
  under each, and a faithful stand-in;
* claim 9 has two clauses, the second with only a perturbation (10), and
  no faithful stand-in;
* claim 10 has one clause with both a wrong-world stand-in and a perturbation
  (11), a faithful stand-in, and control 1;
* unreachable stand-ins for `about`s 0 and 2, and for 3, which has no tested claim. -/
def base : Model Nat Nat Nat Nat where
  claims := [tested 0 0 (some 1) [0] [1], tested 1 0 none [0, 1] [2],
    ⟨2, 1, [0], [], .unverifiedSource⟩, tested 3 0 none [0, 1] [2, 2, 5],
    tested 4 0 (some 1) [0, 0] [1], tested 5 2 none [7] [6],
    tested 6 0 none [] [5, 2, 5], tested 7 0 (some 6) [] [2],
    ⟨8, 0, [0, 1], [(1, 0)], .verifiedTest none [0] [(0, 2), (1, 5)] []⟩,
    ⟨9, 0, [0, 1], [], .verifiedTest none [] [(0, 2)] [(1, 10)]⟩,
    ⟨10, 0, [0], [], .verifiedTest (some 1) [0] [(0, 5)] [(0, 11)]⟩]
  standIns := [⟨0, 0⟩, ⟨1, 0⟩, ⟨2, 0⟩, ⟨5, 0⟩, ⟨6, 2⟩, ⟨7, 2⟩, ⟨8, 1⟩]
  perturbations := [⟨10, 0⟩, ⟨11, 0⟩]
  unreachable := [0, 2, 3]

theorem base_wf : WF base :=
  (validate_eq_nil_iff base).mp (by decide)

/-! ## Theorem 2: every rule can be broken alone

Each witness is `base` with one edit. -/

/-- Rule `r` can be broken alone: some model breaks it and no other rule. -/
def Live (r : Rule) : Prop :=
  ∃ m : Model Nat Nat Nat Nat, (∃ e, e.rule = r ∧ Violates m e) ∧
    ∀ e, e.rule ≠ r → ¬ Violates m e

/-- A model whose errors are all of rule `r`, and not none, shows `r` live. -/
theorem live_of (r : Rule) (m : Model Nat Nat Nat Nat) (hne : allErrs m ≠ [])
    (hall : ∀ e ∈ allErrs m, e.rule = r) : Live r := by
  refine ⟨m, ?_, fun e hr hv => hr (hall e ((mem_allErrs m e).mpr hv))⟩
  obtain ⟨e, he⟩ := List.exists_mem_of_ne_nil _ hne
  exact ⟨e, hall e he, (mem_allErrs m e).mp he⟩

/-- `base` with claim `i` replaced. -/
def withClaim (i : Nat) (c : Claim Nat Nat Nat Nat) : Model Nat Nat Nat Nat :=
  { base with claims := base.claims.set i c }

/-- `base` with perturbation at position `i` replaced. -/
def withPerturbation (i : Nat) (f : WorldDecl Nat Nat Nat) : Model Nat Nat Nat Nat :=
  { base with perturbations := base.perturbations.set i f }

/-- The witness for `dupClause`: claim 8 lists clause 1 twice. -/
def wDupClause : Model Nat Nat Nat Nat :=
  withClaim 8 ⟨8, 0, [0, 1, 1], [(1, 0)], .verifiedTest none [0] [(0, 2), (1, 5)] []⟩

/-- The witnesses for `undeclaredClause` at its further positions: a
`perturbs` key, the needing side of `needs`, the needed side. -/
def wUndeclaredPerturbs : Model Nat Nat Nat Nat :=
  withClaim 10 ⟨10, 0, [0], [], .verifiedTest (some 1) [0] [(0, 5)] [(1, 11)]⟩

def wUndeclaredNeeder : Model Nat Nat Nat Nat :=
  withClaim 8 ⟨8, 0, [0, 1], [(1, 0), (2, 0)], .verifiedTest none [0] [(0, 2), (1, 5)] []⟩

def wUndeclaredNeeded : Model Nat Nat Nat Nat :=
  withClaim 8 ⟨8, 0, [0, 1], [(1, 0), (1, 2)], .verifiedTest none [0] [(0, 2), (1, 5)] []⟩

/-- The witnesses for `needsCycle`: mutual needs, and a self-need. -/
def wNeedsCycle : Model Nat Nat Nat Nat :=
  withClaim 8 ⟨8, 0, [0, 1], [(1, 0), (0, 1)], .verifiedTest none [0] [(0, 2), (1, 5)] []⟩

def wSelfNeed : Model Nat Nat Nat Nat :=
  withClaim 8 ⟨8, 0, [0, 1], [(1, 0), (0, 0)], .verifiedTest none [0] [(0, 2), (1, 5)] []⟩

/-- The witness for `sharedWrongWorld`: claim 8 lists stand-in 2 under both
clauses. -/
def wSharedWrongWorld : Model Nat Nat Nat Nat :=
  withClaim 8 ⟨8, 0, [0, 1], [(1, 0)], .verifiedTest none [0] [(0, 2), (1, 5), (1, 2)] []⟩

/-- The witness for `clauseNoWrongWorld`: claim 9's second clause loses its
perturbation, its only wrong world; the claim still names a wrong-world
stand-in. -/
def wClauseNoWrongWorld : Model Nat Nat Nat Nat :=
  withClaim 9 ⟨9, 0, [0, 1], [], .verifiedTest none [] [(0, 2)] []⟩

/-- The witness for `missingPerturbation`. -/
def wMissingPerturbation : Model Nat Nat Nat Nat :=
  withClaim 9 ⟨9, 0, [0, 1], [], .verifiedTest none [] [(0, 2)] [(1, 12)]⟩

/-- The witness for `aboutViaPerturb`: perturbation 10 moved to `about` 1. -/
def wAboutViaPerturb : Model Nat Nat Nat Nat := withPerturbation 0 ⟨10, 1⟩

/-- A second witness for `dupWorld`: a perturbation with a stand-in's ID (the
ID rule spans stand-ins and perturbations, writer's call 6). -/
def wDupWorldPerturbation : Model Nat Nat Nat Nat :=
  { base with perturbations := base.perturbations ++ [⟨2, 0⟩] }

/-- `base` with stand-in at position `i` replaced. -/

def withStandIn (i : Nat) (f : WorldDecl Nat Nat Nat) : Model Nat Nat Nat Nat :=
  { base with standIns := base.standIns.set i f }

/-- The witness for `badControl`: one edit of `base`, a control naming no
claim on a claim with no faithful stand-in (with one, rule 9 fires too). -/
def wBadControl : Model Nat Nat Nat Nat := (withClaim 0 (tested 0 0 (some 19) [] [1]))

theorem live_badControl : Live .badControl :=
  live_of _ wBadControl (by decide) (by decide)

/-- The witness for `dupClaim`: one edit of `base`. -/
def wDupClaim : Model Nat Nat Nat Nat := { base with claims := base.claims ++ [tested 3 0 none [0] [2]] }

theorem live_dupClaim : Live .dupClaim :=
  live_of _ wDupClaim (by decide) (by decide)

/-- The witness for `dupWorld`: one edit of `base`. -/
def wDupWorld : Model Nat Nat Nat Nat := { base with standIns := base.standIns ++ [⟨2, 0⟩] }

theorem live_dupWorld : Live .dupWorld :=
  live_of _ wDupWorld (by decide) (by decide)

/-- The witness for `dupUnreachable`: one edit of `base`. -/
def wDupUnreachable : Model Nat Nat Nat Nat := { base with unreachable := [0, 2, 3, 3] }

theorem live_dupUnreachable : Live .dupUnreachable :=
  live_of _ wDupUnreachable (by decide) (by decide)

/-- The witness for `controlHasControl`: one edit of `base`. -/
def wControlHasControl : Model Nat Nat Nat Nat := (withClaim 1 (tested 1 0 (some 3) [0, 1] [2]))

theorem live_controlHasControl : Live .controlHasControl :=
  live_of _ wControlHasControl (by decide) (by decide)

/-- The witness for `controlAbout`: one edit of `base`, claim 7 moved to
`about` 2 (its wrong-world stand-in with it), its control left in `about` 0. -/
def wControlAbout : Model Nat Nat Nat Nat := (withClaim 7 (tested 7 2 (some 6) [] [6]))

theorem live_controlAbout : Live .controlAbout :=
  live_of _ wControlAbout (by decide) (by decide)

theorem live_clauseNoWrongWorld : Live .clauseNoWrongWorld :=
  live_of _ wClauseNoWrongWorld (by decide) (by decide)

/-- The witness for `missingStandIn`: one edit of `base`. -/
def wMissingStandIn : Model Nat Nat Nat Nat := (withClaim 3 (tested 3 0 none [0, 1] [2, 2, 5, 9]))

theorem live_missingStandIn : Live .missingStandIn :=
  live_of _ wMissingStandIn (by decide) (by decide)

/-- The witness for `missingFaithful`: one edit of `base`. -/
def wMissingFaithful : Model Nat Nat Nat Nat := (withClaim 3 (tested 3 0 none [0, 1, 9] [2, 2, 5]))

theorem live_missingFaithful : Live .missingFaithful :=
  live_of _ wMissingFaithful (by decide) (by decide)

/-- The witness for `aboutViaFaithful`: one edit of `base`. -/
def wAboutViaFaithful : Model Nat Nat Nat Nat := (withStandIn 5 ⟨7, 1⟩)

theorem live_aboutViaFaithful : Live .aboutViaFaithful :=
  live_of _ wAboutViaFaithful (by decide) (by decide)

/-- The witness for `aboutViaFailsIf`: one edit of `base`. The stand-in with
the wrong `about` is claim 3's third wrong-world stand-in, not its first. -/
def wAboutViaFailsIf : Model Nat Nat Nat Nat := (withStandIn 3 ⟨5, 1⟩)

theorem live_aboutViaFailsIf : Live .aboutViaFailsIf :=
  live_of _ wAboutViaFailsIf (by decide) (by decide)

/-- The witness for `bothRoles`: one edit of `base`. -/
def wBothRoles : Model Nat Nat Nat Nat := (withClaim 3 (tested 3 0 none [0, 1, 2] [2, 2, 5]))

theorem live_bothRoles : Live .bothRoles :=
  live_of _ wBothRoles (by decide) (by decide)

/-- The witness for `controlNotFaithful`: one edit of `base`. -/
def wControlNotFaithful : Model Nat Nat Nat Nat := (withClaim 4 (tested 4 0 (some 1) [0, 2] [1]))

theorem live_controlNotFaithful : Live .controlNotFaithful :=
  live_of _ wControlNotFaithful (by decide) (by decide)

/-- The witness for `noUnreachable`: one edit of `base`. -/
def wNoUnreachable : Model Nat Nat Nat Nat := { base with unreachable := [2, 3] }

theorem live_noUnreachable : Live .noUnreachable :=
  live_of _ wNoUnreachable (by decide) (by decide)

/-- The witness for `noClauses`: one edit of `base`, the source claim with
no clauses (a tested claim with none would also break `undeclaredClause`
at each `failsIf` key). -/
def wNoClauses : Model Nat Nat Nat Nat := (withClaim 2 ⟨2, 1, [], [], .unverifiedSource⟩)

theorem live_noClauses : Live .noClauses :=
  live_of _ wNoClauses (by decide) (by decide)

/-- The witness for `undeclaredClause`: one edit of `base`, claim 3 lists
wrong-world stand-in 5 under clause 1, which it doesn't declare. -/
def wUndeclaredClause : Model Nat Nat Nat Nat :=
  (withClaim 3 ⟨3, 0, [0], [], .verifiedTest none [0, 1] [(0, 2), (0, 2), (1, 5)] []⟩)

theorem live_undeclaredClause : Live .undeclaredClause :=
  live_of _ wUndeclaredClause (by decide) (by decide)

theorem live_undeclaredClause_perturbs : Live .undeclaredClause :=
  live_of _ wUndeclaredPerturbs (by decide) (by decide)

theorem live_undeclaredClause_needer : Live .undeclaredClause :=
  live_of _ wUndeclaredNeeder (by decide) (by decide)

theorem live_undeclaredClause_needed : Live .undeclaredClause :=
  live_of _ wUndeclaredNeeded (by decide) (by decide)

theorem live_dupClause : Live .dupClause :=
  live_of _ wDupClause (by decide) (by decide)

theorem live_needsCycle : Live .needsCycle :=
  live_of _ wNeedsCycle (by decide) (by decide)

theorem live_needsCycle_self : Live .needsCycle :=
  live_of _ wSelfNeed (by decide) (by decide)

theorem live_sharedWrongWorld : Live .sharedWrongWorld :=
  live_of _ wSharedWrongWorld (by decide) (by decide)

theorem live_missingPerturbation : Live .missingPerturbation :=
  live_of _ wMissingPerturbation (by decide) (by decide)

theorem live_aboutViaPerturb : Live .aboutViaPerturb :=
  live_of _ wAboutViaPerturb (by decide) (by decide)

theorem live_dupWorld_perturbation : Live .dupWorld :=
  live_of _ wDupWorldPerturbation (by decide) (by decide)

/-- The proved witnesses, by rule, for the fixtures. -/
def witnesses : List (String × Model Nat Nat Nat Nat) :=
  [("badControl", wBadControl),
  ("dupClaim", wDupClaim),
  ("dupWorld", wDupWorld),
  ("dupUnreachable", wDupUnreachable),
  ("controlHasControl", wControlHasControl),
  ("controlAbout", wControlAbout),
  ("dupWorld perturbation", wDupWorldPerturbation),
  ("clauseNoWrongWorld", wClauseNoWrongWorld),
  ("missingStandIn", wMissingStandIn),
  ("noClauses", wNoClauses),
  ("undeclaredClause", wUndeclaredClause),
  ("undeclaredClause perturbs", wUndeclaredPerturbs),
  ("undeclaredClause needer", wUndeclaredNeeder),
  ("undeclaredClause needed", wUndeclaredNeeded),
  ("dupClause", wDupClause),
  ("needsCycle", wNeedsCycle),
  ("needsCycle self", wSelfNeed),
  ("sharedWrongWorld", wSharedWrongWorld),
  ("missingPerturbation", wMissingPerturbation),
  ("aboutViaPerturb", wAboutViaPerturb),
  ("missingFaithful", wMissingFaithful),
  ("aboutViaFaithful", wAboutViaFaithful),
  ("aboutViaFailsIf", wAboutViaFailsIf),
  ("bothRoles", wBothRoles),
  ("controlNotFaithful", wControlNotFaithful),
  ("noUnreachable", wNoUnreachable)]

/-- Theorem 2: every rule is live. -/
theorem all_live (r : Rule) : Live r := by
  cases r
  · exact live_dupClaim
  · exact live_dupWorld
  · exact live_dupUnreachable
  · exact live_badControl
  · exact live_controlHasControl
  · exact live_controlAbout
  · exact live_clauseNoWrongWorld
  · exact live_missingStandIn
  · exact live_noClauses
  · exact live_undeclaredClause
  · exact live_dupClause
  · exact live_needsCycle
  · exact live_sharedWrongWorld
  · exact live_missingPerturbation
  · exact live_aboutViaPerturb

  · exact live_missingFaithful
  · exact live_aboutViaFaithful
  · exact live_aboutViaFailsIf
  · exact live_bothRoles
  · exact live_controlNotFaithful
  · exact live_noUnreachable

end Nullius.Model
