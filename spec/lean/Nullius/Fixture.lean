import Nullius.Verdict
import Nullius.NonVacuous

/-!
# Fixtures: what `validate` and the verdict say on a corpus, as JSON

M4a, ahead of the Rust core: `lake exe fixtures <dir>` writes
`validate.json` and `verdict.json`; `just spec` regenerates them into
scratch and fails on any difference from `spec/lean/fixtures/`, so a
change in Lean's behaviour shows as a reviewed diff. Format v5 (v4 with the stand-in rename: the model's `stand_ins` and
`unreachable`, each `fails_if` entry's `stand_in`, the run tables
`stand_in` and `unreachable`, each row's and error's `world` or `stand_in`,
the rule codes `dup_world`, `missing_stand_in`, `dup_unreachable` and
`no_unreachable`, and IDs `w0`, `w1`, …; v4 was v3 with
each claim's `needs`, each evidence's `perturbs`, and the model's
`perturbations`, Decision 37; a perturbation's rows are `proc` rows keyed
by its ID. v3 was v2 with clauses: each claim's `clauses`, `fails_if`
entries keyed by clause, and the clause in each `fake`, `real` and `proc`
row; v2 was v1, which added the in-process rows `proc` (Decision 33), with
the verdicts key `vendor` renamed `real_tier` (Decision 35)): the Rust core
reads both files strictly (M4b).


Everything here is gated and kernel-checked; the executable only writes
the strings. The strings themselves are computed by compiled code, which
trusts the Lean compiler and Init's compiled substitutions (`extern`,
`implemented_by`, `csimp`). Inside Nullius the gate bans the first two, not
`csimp`, which needs a theorem that the two functions are equal, gated and
kernel-checked like any other. Strings are built
from fixed ASCII names and numbers, so `jStr` doesn't escape. Every
exported answer comes from `validate` (theorem 1) or
the checker verdict (theorem 3) on a finite run, `tabulate`, proved to
give each claim the verdict the full run gives (`tabulate_fast`,
`tabulate_real_tier`). The encoder's field mapping is unproved; the Rust
reader cross-checks it. The verdict cases use `base`, well formed by
`base_wf` (Decision 26: the verdict is defined for well-formed models).
-/

namespace Nullius.Model

open Nullius.Control (Outcome)

/-- A finite run: rows; a key with no row = the run didn't happen. -/
structure RunL (C F A K : Type) where
  standIn : List ((C × K × F) × Outcome)
  unreachable : List ((C × A) × Outcome)
  real : List ((C × K) × Outcome)
  ctl : List ((C × C) × Outcome)
  proc : List ((C × K × F) × Outcome)
  deriving DecidableEq

def look {K : Type} [BEq K] (l : List (K × Outcome)) (k : K) : Option Outcome :=
  (l.find? (·.1 == k)).map (·.2)

variable {C F A K : Type} [DecidableEq C] [DecidableEq F] [DecidableEq A] [DecidableEq K]

def RunL.toRun (r : RunL C F A K) : Run C F A K where
  standIn i j g := look r.standIn (i, j, g)
  unreachable i a := look r.unreachable (i, a)
  real i j := look r.real (i, j)
  ctl i k := look r.ctl (i, k)
  proc i j g := look r.proc (i, j, g)

/-- Rows of `r` at the keys `ks`, `none` rows dropped. -/
def rows {K : Type} (ks : List K) (f : K → Option Outcome) : List (K × Outcome) :=
  ks.filterMap fun k => (f k).map (k, ·)
/-- Stand-in-run keys, and in-process keys (Decision 33): per claim and clause,
every stand-in and perturbation of `m` and every `faithful`, `fails_if` and
`perturbs` entry; and each `fails_if` and `perturbs` entry with its own
clause. A superset of the keys the verdict reads, so the fixtures also hold
rows the verdict must ignore (every in-process row of a claim with a
faithful stand-in, every fast row at a perturbation's ID, for two). -/
def worldKeys (m : Model C F A K) : List (C × K × F) :=
  (m.claims.flatMap fun c =>
    (c.clauses.flatMap fun j =>
      (m.standIns.map (·.id) ++ m.perturbations.map (·.id) ++ c.faithful ++
        (c.failsIf ++ c.perturbs).map (·.2)).map (c.id, j, ·)) ++
    (c.failsIf ++ c.perturbs).map fun p => (c.id, p.1, p.2)).eraseDups


/-- Real-run keys: per claim, each of its clauses. -/
def realKeys (m : Model C F A K) : List (C × K) :=
  (m.claims.flatMap fun c => c.clauses.map (c.id, ·)).eraseDups

/-- Unreachable-run keys: per claim, its own `about` and every unreachable stand-in's. -/
def unreachableKeys (m : Model C F A K) : List (C × A) :=
  (m.claims.flatMap fun c => (c.about :: m.unreachable).map (c.id, ·)).eraseDups

/-- Control-run keys: per claim, every control any claim of `m` names. -/
def ctlKeys (m : Model C F A K) : List (C × C) :=
  (m.claims.flatMap fun c => (m.claims.flatMap (·.control?.toList)).map (c.id, ·)).eraseDups

/-- `r` cut to finite rows: the keys the verdict reads, and the unread
stand-in, unreachable, control and in-process keys above. -/
def tabulate (m : Model C F A K) (r : Run C F A K) : RunL C F A K where
  standIn := rows (worldKeys m) fun (i, j, g) => r.standIn i j g
  unreachable := rows (unreachableKeys m) fun (i, a) => r.unreachable i a
  real := rows (realKeys m) fun (i, j) => r.real i j
  ctl := rows (ctlKeys m) fun (i, k) => r.ctl i k
  proc := rows (worldKeys m) fun (i, j, g) => r.proc i j g

theorem mem_rows {K : Type} {ks : List K} {f : K → Option Outcome} {k : K} {o : Outcome} :
    (k, o) ∈ rows ks f ↔ k ∈ ks ∧ f k = some o := by
  simp [rows]

theorem look_rows {K : Type} [DecidableEq K] (ks : List K) (f : K → Option Outcome) (k : K)
    (hk : k ∈ ks) : look (rows ks f) k = f k := by
  unfold look
  cases h : (rows ks f).find? (·.1 == k) with
  | some p =>
    have hm := List.mem_of_find?_eq_some h
    have hp := List.find?_some h
    obtain ⟨k', o⟩ := p
    simp at hp; subst hp
    exact ((mem_rows.mp hm).2).symm
  | none =>
    cases hf : f k with
    | none => rfl
    | some o =>
      have := List.find?_eq_none.mp h (k, o) (mem_rows.mpr ⟨hk, hf⟩)
      simp at this

theorem all_congr' {X : Type} {l : List X} {p q : X → Bool} (h : ∀ x ∈ l, p x = q x) :
    l.all p = l.all q := by
  induction l <;> simp_all

omit [DecidableEq C] [DecidableEq F] [DecidableEq A] in
/-- Isolation reads a run's rows only at the listed clause and the claim's
clauses. -/
theorem isolatedB_congr {c : Claim C F A K} {k : K} {row row' : K → Option Outcome}
    (h : ∀ j, (j = k ∨ j ∈ c.clauses) → row j = row' j) :
    isolatedB c k row = isolatedB c k row' := by
  unfold isolatedB
  rw [h k (Or.inl rfl), all_congr' fun j hj => by rw [h j (Or.inr hj)]]

omit [DecidableEq A] in
/-- A key of `worldKeys`: a listed entry, or a clause with a faithful stand-in or
a listed wrong world's ID. -/
theorem mem_worldKeys {m : Model C F A K} {c : Claim C F A K} (hc : c ∈ m.claims) {j : K} {g : F}
    (h : (j ∈ c.clauses ∧ (g ∈ c.faithful ∨ ∃ p ∈ c.failsIf ++ c.perturbs, p.2 = g)) ∨
      (j, g) ∈ c.failsIf ++ c.perturbs) :
    (c.id, j, g) ∈ worldKeys m := by
  unfold worldKeys
  rw [List.mem_eraseDups]
  simp only [List.mem_flatMap, List.mem_map, List.mem_append]
  rcases h with ⟨hj, hg | ⟨p, hp, rfl⟩⟩ | hg
  · exact ⟨c, hc, Or.inl ⟨j, hj, g, Or.inl (Or.inr hg), rfl⟩⟩
  · exact ⟨c, hc, Or.inl ⟨j, hj, p.2, Or.inr ⟨p, by simpa using hp, rfl⟩, rfl⟩⟩
  · exact ⟨c, hc, Or.inr ⟨(j, g), by simpa using hg, rfl⟩⟩

omit [DecidableEq A] in
/-- The rows isolation reads for a listed entry
 `p`: its own clause, and
every clause of the claim. -/
theorem listed_keys
 {m : Model C F A K} {c : Claim C F A K} (hc : c ∈ m.claims) {p : K × F}
    (hp : p ∈ c.failsIf ++ c.perturbs) {j : K} (hj : j = p.1 ∨ j ∈ c.clauses) :
    (c.id, j, p.2) ∈ worldKeys m := by
  rcases hj with rfl | hj
  · exact mem_worldKeys hc (Or.inr (by simpa using hp))
  · exact mem_worldKeys hc (Or.inl ⟨hj, Or.inr ⟨p, hp, rfl⟩⟩)

/-- The finite rows give every claim of `m` the fast verdict the table gives:
the verdict reads no row the tabulation drops. -/
theorem tabulate_fast (m : Model C F A K) (r : Run C F A K) (c : Claim C F A K)
    (hc : c ∈ m.claims) :
    verdictFast (tabulate m r).toRun c = verdictFast r c := by
  have hF : ∀ j g, (c.id, j, g) ∈ worldKeys m →
      (tabulate m r).toRun.standIn c.id j g = r.standIn c.id j g := fun j g hk => by
    simp only [RunL.toRun, tabulate]
    exact look_rows _ (fun p => r.standIn p.1 p.2.1 p.2.2) (c.id, j, g) hk
  have hD : (tabulate m r).toRun.unreachable c.id c.about = r.unreachable c.id c.about := by
    simp only [RunL.toRun, tabulate, unreachableKeys]
    apply look_rows _ (fun p => r.unreachable p.1 p.2) (c.id, c.about)
    rw [List.mem_eraseDups]
    simp only [List.mem_flatMap, List.mem_map, List.mem_cons]
    exact ⟨c, hc, c.about, Or.inl rfl, rfl⟩
  unfold verdictFast
  cases he : c.evidence with
  | unverifiedSource => rfl
  | verifiedTest k fa fs ps =>
    have hfs : c.failsIf = fs := by simp [Claim.failsIf, he]
    have hfa : c.faithful = fa := by simp [Claim.faithful, he]
    have hA : fa.all (fun g => c.clauses.all fun j =>
          (tabulate m r).toRun.standIn c.id j g == some .pass) =
        fa.all (fun g => c.clauses.all fun j => r.standIn c.id j g == some .pass) :=
      all_congr' fun g hg => all_congr' fun j hj => by
        rw [hF j g (mem_worldKeys hc (Or.inl ⟨hj, Or.inl (hfa ▸ hg)⟩))]
    have hW : fs.all (fun p => isolatedB c p.1 ((tabulate m r).toRun.standIn c.id · p.2)) =
        fs.all (fun p => isolatedB c p.1 (r.standIn c.id · p.2)) :=
      all_congr' fun p hp => isolatedB_congr fun j hj =>
        hF j p.2 (listed_keys hc (by simp [hfs ▸ hp]) hj)
    simp only [hA, hW, hD]

theorem tabulate_real_tier (m : Model C F A K) (r : Run C F A K) (c : Claim C F A K)
    (hc : c ∈ m.claims) :
    verdictRealTier (tabulate m r).toRun c = verdictRealTier r c := by
  have hR : c.clauses.all (fun j => (tabulate m r).toRun.real c.id j == some .pass) =
      c.clauses.all (fun j => r.real c.id j == some .pass) :=
    all_congr' fun j hj => by
      have : (tabulate m r).toRun.real c.id j = r.real c.id j := by
        simp only [RunL.toRun, tabulate, realKeys]
        apply look_rows _ (fun p => r.real p.1 p.2) (c.id, j)
        rw [List.mem_eraseDups]
        simp only [List.mem_flatMap, List.mem_map]
        exact ⟨c, hc, j, hj, rfl⟩
      rw [this]
  have hP : ∀ j g, (c.id, j, g) ∈ worldKeys m →
      (tabulate m r).toRun.proc c.id j g = r.proc c.id j g := fun j g hk => by
    simp only [RunL.toRun, tabulate]
    exact look_rows _ (fun p => r.proc p.1 p.2.1 p.2.2) (c.id, j, g) hk
  have hI : c.failsIf.all (fun p => isolatedB c p.1 ((tabulate m r).toRun.proc c.id · p.2)) =
      c.failsIf.all (fun p => isolatedB c p.1 (r.proc c.id · p.2)) :=
    all_congr' fun p hp => isolatedB_congr fun j hj =>
      hP j p.2 (listed_keys hc (by simp [hp]) hj)
  have hQ : c.perturbs.all (fun p => isolatedB c p.1 ((tabulate m r).toRun.proc c.id · p.2)) =
      c.perturbs.all (fun p => isolatedB c p.1 (r.proc c.id · p.2)) :=
    all_congr' fun p hp => isolatedB_congr fun j hj =>
      hP j p.2 (listed_keys hc (by simp [hp]) hj)
  unfold verdictRealTier
  rw [hR, hI, hQ]
  cases hk : c.control? with
  | none => rfl
  | some k =>
    have : (tabulate m r).toRun.ctl c.id k = r.ctl c.id k := by
      simp only [RunL.toRun, tabulate, ctlKeys]
      apply look_rows _ (fun p => r.ctl p.1 p.2) (c.id, k)
      rw [List.mem_eraseDups]
      simp only [List.mem_flatMap, List.mem_map, Option.mem_toList]
      exact ⟨c, hc, k, ⟨c, hc, hk⟩, rfl⟩
    simp [this]

end Nullius.Model

namespace Nullius.Model
open Nullius.Control (Outcome)

/-! ## JSON, by hand. Every string written is built from fixed ASCII and Nat. -/

def jStr (s : String) : String := "\"" ++ s ++ "\""
def jArr (xs : List String) : String := "[" ++ ",".intercalate xs ++ "]"
def jObj (kvs : List (String × String)) : String :=
  "{" ++ ",".intercalate (kvs.map fun (k, v) => jStr k ++ ":" ++ v) ++ "}"
def cId (i : Nat) : String := jStr ("c" ++ toString i)
def wId (i : Nat) : String := jStr ("w" ++ toString i)
def aId (i : Nat) : String := jStr ("a" ++ toString i)
def kId (i : Nat) : String := jStr ("k" ++ toString i)

def jEvidence : Evidence Nat Nat Nat → String
  | .verifiedTest k fa fs ps => jObj [("kind", jStr "verified.test"),
      ("control", match k with | none => "null" | some k => cId k), ("faithful", jArr (fa.map wId)),
      ("fails_if", jArr (fs.map fun (j, g) => jObj [("clause", kId j), ("stand_in", wId g)])),
      ("perturbs", jArr (ps.map fun (j, g) => jObj [("clause", kId j), ("perturbation", wId g)]))]
  | .unverifiedSource => jObj [("kind", jStr "unverified.source")]

def jWorldDecl (f : WorldDecl Nat Nat Nat) : String := jObj [("id", wId f.id), ("about", aId f.about)]

def jModel (m : Model Nat Nat Nat Nat) : String := jObj [
  ("claims", jArr (m.claims.map fun c => jObj [("id", cId c.id), ("about", aId c.about),
    ("clauses", jArr (c.clauses.map kId)),
    ("needs", jArr (c.needs.map fun (j, k) => jObj [("clause", kId j), ("needs", kId k)])),
    ("evidence", jEvidence c.evidence)])),
  ("stand_ins", jArr (m.standIns.map jWorldDecl)),
  ("perturbations", jArr (m.perturbations.map jWorldDecl)),
  ("unreachable", jArr (m.unreachable.map aId))]

/-- Named fields: constructors differ in argument order (`bothRoles f c`,
`aboutViaFailsIf c f`). Exhaustive, so a new error fails to compile here. -/
def jErr : Err Nat Nat Nat Nat → String
  | .dupClaim c => jObj [("rule", jStr "dup_claim"), ("claim", cId c)]
  | .dupWorld f => jObj [("rule", jStr "dup_world"), ("world", wId f)]
  | .dupUnreachable a => jObj [("rule", jStr "dup_unreachable"), ("about", aId a)]
  | .badControl c k => jObj [("rule", jStr "bad_control"), ("claim", cId c), ("control", cId k)]
  | .controlHasControl c k => jObj [("rule", jStr "control_has_control"), ("claim", cId c), ("control", cId k)]
  | .controlAbout c k => jObj [("rule", jStr "control_about"), ("claim", cId c), ("control", cId k)]
  | .clauseNoWrongWorld c k => jObj [("rule", jStr "clause_no_wrong_world"), ("claim", cId c), ("clause", kId k)]
  | .missingStandIn c f => jObj [("rule", jStr "missing_stand_in"), ("claim", cId c), ("stand_in", wId f)]
  | .noClauses c => jObj [("rule", jStr "no_clauses"), ("claim", cId c)]
  | .undeclaredClause c k => jObj [("rule", jStr "undeclared_clause"), ("claim", cId c), ("clause", kId k)]
  | .dupClause c k => jObj [("rule", jStr "dup_clause"), ("claim", cId c), ("clause", kId k)]
  | .needsCycle c k => jObj [("rule", jStr "needs_cycle"), ("claim", cId c), ("clause", kId k)]
  | .sharedWrongWorld c f => jObj [("rule", jStr "shared_wrong_world"), ("claim", cId c), ("world", wId f)]
  | .missingPerturbation c f => jObj [("rule", jStr "missing_perturbation"), ("claim", cId c), ("perturbation", wId f)]
  | .aboutViaPerturb c f => jObj [("rule", jStr "about_via_perturb"), ("claim", cId c), ("perturbation", wId f)]
  | .missingFaithful c f => jObj [("rule", jStr "missing_faithful"), ("claim", cId c), ("stand_in", wId f)]
  | .aboutViaFaithful c f => jObj [("rule", jStr "about_via_faithful"), ("claim", cId c), ("stand_in", wId f)]
  | .aboutViaFailsIf c f => jObj [("rule", jStr "about_via_fails_if"), ("claim", cId c), ("stand_in", wId f)]
  | .bothRoles f c => jObj [("rule", jStr "both_roles"), ("stand_in", wId f), ("claim", cId c)]
  | .controlNotFaithful f c k => jObj [("rule", jStr "control_not_faithful"), ("stand_in", wId f), ("claim", cId c), ("control", cId k)]
  | .noUnreachable a => jObj [("rule", jStr "no_unreachable"), ("about", aId a)]

def dedupSorted (l : List String) : List String :=
  (l.mergeSort (fun a b => decide (a ≤ b))).eraseDups

/-- `has_duplicate_ids`: some claim ID, stand-in or perturbation ID, or unreachable
stand-in's `about` repeats. Informational: the Rust model keeps lists and
reports these. -/
def jValidateCase (name : String) (m : Model Nat Nat Nat Nat) : String :=
  let dup := !(idDupErrs m).isEmpty || !(repeated m.unreachable).isEmpty
  jObj [("name", jStr name), ("has_duplicate_ids", toString dup), ("model", jModel m),
    ("errors", jArr (dedupSorted ((validate m).map jErr)))]

def jOutcome : Outcome → String
  | .pass => jStr "pass" | .assertFail => jStr "assert_fail" | .error => jStr "error"

def jRun (r : RunL Nat Nat Nat Nat) : String := jObj [
  ("stand_in", jArr (r.standIn.map fun ((i, j, g), o) => jObj [("claim", cId i), ("clause", kId j), ("world", wId g), ("outcome", jOutcome o)])),
  ("unreachable", jArr (r.unreachable.map fun ((i, a), o) => jObj [("claim", cId i), ("about", aId a), ("outcome", jOutcome o)])),
  ("real", jArr (r.real.map fun ((i, j), o) => jObj [("claim", cId i), ("clause", kId j), ("outcome", jOutcome o)])),
  ("ctl", jArr (r.ctl.map fun ((i, k), o) => jObj [("claim", cId i), ("control", cId k), ("outcome", jOutcome o)])),
  ("proc", jArr (r.proc.map fun ((i, j, g), o) => jObj [("claim", cId i), ("clause", kId j), ("world", wId g), ("outcome", jOutcome o)]))]

/-- Exported only through `tabulate` and the proved checker. -/
def jVerdictCase (name : String) (m : Model Nat Nat Nat Nat) (r : Run Nat Nat Nat Nat) : String :=
  let t := tabulate m r
  jObj [("name", jStr name), ("run", jRun t),
    ("verdicts", jArr (m.claims.map fun c => jObj [("claim", cId c.id),
      ("fast", toString (verdictFast t.toRun c)), ("real_tier", toString (verdictRealTier t.toRun c))]))]

/-! ## Corpus -/

def ids : List Nat := [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]

/-- Perturbation IDs: base's two, and one that is no perturbation. -/
def pids : List Nat := [10, 11, 12]

/-- `base` with perturbation `i` dropped, repeated, or changed. -/
def perturbationEdits : List (String × Model Nat Nat Nat Nat) :=
  let ps := base.perturbations
  ps.zipIdx.flatMap (fun (p, i) =>
    [(s!"drop perturbation[{i}]", { base with perturbations := ps.eraseIdx i }),
     (s!"repeat perturbation[{i}]", { base with perturbations := ps ++ [p] })] ++
    ids.map (fun a => (s!"perturbation[{i}] about a{a}", withPerturbation i ⟨p.id, a⟩))) ++
  ids.map (fun g => (s!"perturbations +w{g}", { base with perturbations := ps ++ [⟨g, 0⟩] }))

/-- Models one edit from `base`. A clause, `needs` entry, wrong-world stand-in or
perturbation is added under clause `0` unless the name says `k1`. -/
def edits : List (String × Model Nat Nat Nat Nat) :=
  let cs := base.claims; let fs := base.standIns
  let ev (c : Claim Nat Nat Nat Nat) (k : Option Nat) (fa : List Nat) (fi ps : List (Nat × Nat)) :
      Claim Nat Nat Nat Nat := ⟨c.id, c.about, c.clauses, c.needs, .verifiedTest k fa fi ps⟩
  cs.zipIdx.flatMap (fun (c, i) =>
    [(s!"drop claim[{i}]", { base with claims := cs.eraseIdx i }),
     (s!"repeat claim[{i}]", { base with claims := cs ++ [c] }),
     (s!"claim[{i}] source", withClaim i ⟨c.id, c.about, c.clauses, c.needs, .unverifiedSource⟩),
     (s!"claim[{i}] control none", withClaim i (ev c none c.faithful c.failsIf c.perturbs)),
     (s!"claim[{i}] faithful []", withClaim i (ev c c.control? [] c.failsIf c.perturbs)),
     (s!"claim[{i}] fails_if []", withClaim i (ev c c.control? c.faithful [] c.perturbs)),
     (s!"claim[{i}] perturbs []", withClaim i (ev c c.control? c.faithful c.failsIf [])),
     (s!"claim[{i}] clauses []", withClaim i ⟨c.id, c.about, [], c.needs, c.evidence⟩),
     (s!"claim[{i}] clauses +k1", withClaim i ⟨c.id, c.about, c.clauses ++ [1], c.needs, c.evidence⟩),
     (s!"claim[{i}] clauses +k0", withClaim i ⟨c.id, c.about, c.clauses ++ [0], c.needs, c.evidence⟩),
     (s!"claim[{i}] needs []", withClaim i ⟨c.id, c.about, c.clauses, [], c.evidence⟩)] ++
    ([(1, 0), (0, 1), (0, 0), (1, 1), (2, 0)].map fun (j, k) =>
      (s!"claim[{i}] needs +(k{j},k{k})",
        withClaim i ⟨c.id, c.about, c.clauses, c.needs ++ [(j, k)], c.evidence⟩)) ++
    (match c.evidence with
     | .verifiedTest k fa ((_, g) :: rest) ps =>
       [(s!"claim[{i}] fails_if[0] under k1", withClaim i (ev c k fa ((1, g) :: rest) ps))]
     | _ => []) ++
    (match c.evidence with
     | .verifiedTest k fa fi ((_, g) :: rest) =>
       [(s!"claim[{i}] perturbs[0] under k0", withClaim i (ev c k fa fi ((0, g) :: rest))),
        (s!"claim[{i}] perturbs[0] under k1", withClaim i (ev c k fa fi ((1, g) :: rest)))]
     | _ => []) ++
    ids.map (fun a => (s!"claim[{i}] about a{a}", withClaim i ⟨c.id, a, c.clauses, c.needs, c.evidence⟩)) ++
    ids.map (fun k => (s!"claim[{i}] control c{k}", withClaim i (ev c (some k) c.faithful c.failsIf c.perturbs))) ++
    (List.range c.faithful.length).map (fun j => (s!"claim[{i}] drop faithful[{j}]",
      withClaim i (ev c c.control? (c.faithful.eraseIdx j) c.failsIf c.perturbs))) ++
    ids.map (fun g => (s!"claim[{i}] faithful +w{g}", withClaim i (ev c c.control? (c.faithful ++ [g]) c.failsIf c.perturbs))) ++
    ids.map (fun g => (s!"claim[{i}] fails_if +w{g}", withClaim i (ev c c.control? c.faithful (c.failsIf ++ [(0, g)]) c.perturbs))) ++
    ids.map (fun g => (s!"claim[{i}] fails_if +w{g} under k1", withClaim i (ev c c.control? c.faithful (c.failsIf ++ [(1, g)]) c.perturbs))) ++
    pids.map (fun g => (s!"claim[{i}] perturbs +w{g}", withClaim i (ev c c.control? c.faithful c.failsIf (c.perturbs ++ [(0, g)])))) ++
    pids.map (fun g => (s!"claim[{i}] perturbs +w{g} under k1", withClaim i (ev c c.control? c.faithful c.failsIf (c.perturbs ++ [(1, g)]))))) ++
  fs.zipIdx.flatMap (fun (f, i) =>
    [(s!"drop stand_in[{i}]", { base with standIns := fs.eraseIdx i }),
     (s!"repeat stand_in[{i}]", { base with standIns := fs ++ [f] })] ++
    ids.map (fun a => (s!"stand_in[{i}] about a{a}", withStandIn i ⟨f.id, a⟩))) ++
  perturbationEdits ++
  ids.map (fun a => (s!"unreachable +a{a}", { base with unreachable := base.unreachable ++ [a] })) ++
  (List.range base.unreachable.length).map (fun i => (s!"drop unreachable[{i}]", { base with unreachable := base.unreachable.eraseIdx i }))

/-- Keep the first case of each distinct encoding. -/
def dedupBy {α β : Type} [DecidableEq β] (key : α → β) (l : List α) : List α :=
  (l.foldl (fun (acc : List α × List β) x =>
    if acc.2.contains (key x) then acc else (x :: acc.1, key x :: acc.2)) ([], [])).1.reverse

/-- `base`, the proved witnesses of theorem 2 and rule 2, and every one-edit
neighbour of `base`, distinct models only. -/
def validateCorpus : List (String × Model Nat Nat Nat Nat) :=
  dedupBy (fun (_, m) => m)
    (("base", base) :: witnesses.map (fun (n, m) => (s!"witness {n}", m)) ++ edits ++
      -- an ID error with another error: only the ID error is reported
      [("dup claim and no unreachable stand-in", { wDupClaim with unreachable := [2, 3] }),
       ("dup world and no unreachable stand-in", { wDupWorld with unreachable := [2, 3] }),
      -- with duplicate claim IDs, a repeated unreachable stand-in is not reported
       ("dup claim and dup unreachable stand-in", { wDupClaim with unreachable := [0, 2, 3, 3] }),
      -- duplicate claim and world IDs are both reported
       ("dup claim and dup world", { wDupClaim with standIns := wDupClaim.standIns ++ [⟨2, 0⟩] }),
      -- a repeated unreachable stand-in is not staged: both errors are reported
       ("dup unreachable stand-in and about via faithful", { wAboutViaFaithful with unreachable := [0, 2, 3, 3] })])

def outcomes : List (Option Outcome) := [none, some .pass, some .assertFail, some .error]

def oName : Option Outcome → String
  | none => "none" | some .pass => "pass" | some .assertFail => "assert_fail" | some .error => "error"

open Nullius.Control in
/-- `honestWorld base` with claim `i`'s clause `j` giving `o` against
subject `v` in every healthy setup. -/
def worldWith (i j : Nat) (v : HSubject) (o : Outcome) :
    World Nat Nat Nat Nat Setup3F HSubject :=
  { honestWorld base with
    test := fun i' j' e v' =>
      if i' = i ∧ j' = j ∧ v' = v ∧ e ≠ .broken then o else (honestWorld base).test i' j' e v' }

open Nullius.Control in
/-- Worlds told as stories, for two-clause claims (writer's calls 2 and 3);
each also a one-row change of `green`, or `green` itself, kept under its
own name. Claim 8: stand-in 2 under clause 0, stand-in 5 under clause 1, clause 1
needs clause 0. Claim 9: perturbation 10 under clause 1. -/
def worldCases : List (String × Run Nat Nat Nat Nat) :=
  [("world: careless stand-in w5 breaks c8 k0 too", Run.ofTests base (worldWith 8 0 (.standIn 5) .assertFail)),
   ("world: stand-in w2 breaks the exempt dependent c8 k1", Run.ofTests base (worldWith 8 1 (.standIn 2) .assertFail)),
   ("world: unreachable stand-in passes c8 k0 only", Run.ofTests base (worldWith 8 0 (.unreachable 0) .pass)),
   ("world: unreachable stand-in passes c8 k0 and k1",
     Run.ofTests base { worldWith 8 0 (.unreachable 0) .pass with
       test := fun i j e v => if i = 8 ∧ v = .unreachable 0 ∧ e ≠ .broken then .pass
         else (honestWorld base).test i j e v }),
   ("world: careless perturbation w10 breaks c9 k0 too", Run.ofTests base (worldWith 9 0 (.pert 10) .assertFail)),
   ("world: perturbation w10 changes nothing", Run.ofTests base (worldWith 9 1 (.pert 10) .pass))]

/-- `base`'s green run in the honest world (theorem 4), and each one-row
change of it to every outcome, distinct runs only; then the world cases. -/
def verdictCorpus : List (String × Run Nat Nat Nat Nat) :=
  let g := Run.ofTests base (honestWorld base)
  let keysF := worldKeys base
  (dedupBy (fun (_, r) => tabulate base r) <|
  ("green", g) ::
  ("every row error", ⟨fun _ _ _ => some .error, fun _ _ => some .error, fun _ _ => some .error,
    fun _ _ => some .error, fun _ _ _ => some .error⟩) ::
  ("every row missing", ⟨fun _ _ _ => none, fun _ _ => none, fun _ _ => none, fun _ _ => none,
    fun _ _ _ => none⟩) ::
  (keysF.flatMap fun (i, j, f) => outcomes.map fun o =>
    (s!"stand_in c{i} k{j} w{f} {oName o}", { g with standIn := fun i' j' f' =>
      if (i', j', f') = (i, j, f) then o else g.standIn i' j' f' })) ++
  (unreachableKeys base |>.flatMap fun (c, a) => outcomes.map fun o =>
    (s!"unreachable c{c} a{a} {oName o}", { g with unreachable := fun i a' => if (i, a') = (c, a) then o else g.unreachable i a' })) ++
  (realKeys base |>.flatMap fun (c, j) => outcomes.map fun o =>
    (s!"real c{c} k{j} {oName o}", { g with real := fun i j' => if (i, j') = (c, j) then o else g.real i j' })) ++
  (ctlKeys base |>.flatMap fun (c, k) => outcomes.map fun o =>
    (s!"ctl c{c} c{k} {oName o}", { g with ctl := fun i k' => if (i, k') = (c, k) then o else g.ctl i k' })) ++
  (keysF.flatMap fun (i, j, f) => outcomes.map fun o =>
    (s!"proc c{i} k{j} w{f} {oName o}", { g with proc := fun i' j' f' =>
      if (i', j', f') = (i, j, f) then o else g.proc i' j' f' }))) ++
  worldCases

def header : String :=
  "{\"format\":\"v5\","

def validateFile : String :=
  header ++ "\"cases\":[\n" ++
    ",\n".intercalate (validateCorpus.map fun (n, m) => jValidateCase n m) ++ "\n]}\n"

def verdictFile : String :=
  header ++ "\"model\":" ++ jModel base ++ ",\"cases\":[\n" ++
    ",\n".intercalate (verdictCorpus.map fun (n, r) => jVerdictCase n base r) ++ "\n]}\n"

end Nullius.Model
