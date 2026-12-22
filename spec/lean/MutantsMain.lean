/-!
`lake exe mutants` runs the mutants in `mutants.txt`, from the directory
holding it (`spec/lean`).

Each mutant is applied to one copy of `spec/lean` and must make the build
fail. A broken proof script is not enough: the mutant must also show that
the statement of the theorem it names is false, in one of two ways.

* By `decide`: the named declaration fails with "`decide` proved that the
  proposition ... is false", which the kernel computed on a concrete model.
* By refutations (`statement = ...` and one or more `refute = ...`): on the
  unmutated copy the runner checks that the named theorem proves
  `statement`; each refutation is a proof of `¬ (statement)` that must
  compile under the mutant and fail on the unmutated code. They are built
  as a module of the library (so its options apply), gated and re-checked
  by leanchecker, so `sorry` or a new axiom can't refute. They import
  `import = ...` (default `Nullius.Model`) inside `namespace = ...`
  (default `Nullius.Model`); definitions a mutant changes live in modules
  apart from the theorems about them.

`lake exe mutants <dir>` copies `spec/lean` into the empty scratch
directory `<dir>` (`scripts/spec-mutants` makes it and removes it). The copy
is built first and restored after each mutant. Each command gets
`timeoutMs` and runs in its own process group, killed whole on timeout.
-/

structure Edit where
  file : String
  old : String
  new : String

structure Mutant where
  name : String
  expect : String := ""
  statement : Option String := none
  refutes : Array String := #[]
  /-- The module the refutations import, and their namespace. -/
  imports : String := "Nullius.Model"
  ns : String := "Nullius.Model"
  edits : Array Edit := #[]

def timeoutMs : Nat := 600000

def decideFalse : String := "`decide` proved that the proposition"

def refuteModule : String := "Nullius.MutantRefute"

def refuteFile : String := "Nullius/MutantRefute.lean"

def isName (s : String) : Bool :=
  !s.isEmpty && s.all fun c => c.isAlphanum || c == '.' || c == '_'

def die {α : Type} (msg : String) : IO α :=
  throw (IO.userError s!"mutants: {msg}")

def unescape (s : String) : String := s.replace "\\n" "\n"

def occurrences (s pat : String) : Nat := (s.splitOn pat).length - 1

/-- Parse `mutants.txt`. -/
def parse (text : String) : IO (Array Mutant) := do
  let mut ms : Array Mutant := #[]
  for line in text.splitOn "\n" do
    if line.trimAscii.copy.isEmpty || line.startsWith "#" then continue
    if line.startsWith "[" && line.endsWith "]" then
      ms := ms.push { name := ((line.drop 1).dropEnd 1).copy }
      continue
    match line.splitOn " = ", ms.back? with
    | key :: rest@(_ :: _), some m =>
      let value := unescape (" = ".intercalate rest)
      let m ← match key with
        | "expect" => pure { m with expect := value }
        | "statement" => pure { m with statement := some value }
        | "refute" => pure { m with refutes := m.refutes.push value }
        | "import" => pure { m with imports := value }
        | "namespace" => pure { m with ns := value }
        | "file" => pure { m with edits := m.edits.push ⟨value, "", ""⟩ }
        | "old" | "new" =>
          match m.edits.back? with
          | some e =>
            let e := if key == "old" then { e with old := value } else { e with new := value }
            pure { m with edits := m.edits.pop.push e }
          | none => die s!"bad line: {line}"
        | _ => die s!"bad line: {line}"
      ms := ms.pop.push m
    | _, _ => die s!"bad line: {line}"
  for m in ms do
    if m.expect.isEmpty || m.edits.isEmpty || m.edits.any (fun e => e.old.isEmpty) then
      die s!"incomplete mutant: {m.name}"
    if m.statement.isSome != !m.refutes.isEmpty then
      die s!"'{m.name}': a statement needs refutations, and refutations a statement"
    unless isName m.expect && isName m.imports && isName m.ns do
      die s!"'{m.name}': expect, import and namespace must be Lean names"
  return ms

/-- Run a shell command line in `cwd` with a timeout; exit code and output.
The command runs in its own process group, whose ID is kept in
`root/pgid` while it runs, so a timeout here, or `scripts/spec-mutants` on
Ctrl-C, kills the whole group (lake and the lean processes under it). -/
def run (root cwd : System.FilePath) (cmdline : String) : IO (UInt32 × String) := do
  let out := root / "output"
  let pgid := root / "pgid"
  let child ← IO.Process.spawn {
    cmd := "sh", args := #["-c", s!"echo $$ > '{pgid}'; exec {cmdline} > '{out}' 2>&1"],
    cwd := cwd, stdin := .null, stdout := .null, stderr := .null, setsid := true }
  let start ← IO.monoMsNow
  let mut code : Option UInt32 := none
  while code.isNone do
    code ← child.tryWait
    if code.isNone then
      if (← IO.monoMsNow) - start > timeoutMs then
        let _ ← IO.Process.output {
          cmd := "sh", args := #["-c", s!"kill -s KILL -- -$(cat '{pgid}')"] }
        let _ ← child.wait
        IO.FS.removeFile pgid
        die s!"timed out after {timeoutMs / 1000} s: {cmdline}"
      IO.sleep 100
  if ← pgid.pathExists then IO.FS.removeFile pgid
  let text ← IO.FS.readFile out
  IO.FS.removeFile out
  return (code.getD 1, text)

/-- The declaration name a line of a file falls in, reading upwards. -/
def declarationAt (lines : Array String) (lineNo : Nat) : Option String := Id.run do
  let keywords := ["theorem", "lemma", "def", "abbrev", "instance", "example",
    "inductive", "structure"]
  let skip := ["private", "protected", "noncomputable"]
  for i in [0:min lineNo lines.size] do
    let line := lines[min lineNo lines.size - 1 - i]!
    let line := if line.startsWith "@[" then
      ((line.splitOn "]").drop 1 |> "]".intercalate).trimAsciiStart.copy else line
    let words := (line.splitOn " ").filter (· ≠ "") |>.dropWhile (skip.contains ·)
    match words with
    | kw :: name :: _ =>
      if keywords.contains kw then
        return some ((name.splitOn ".").getLast!)
    | _ => pure ()
  return none

/-- The text of each error block in Lake's output, by declaration name. -/
def errorsByDeclaration (work : System.FilePath) (output : String) :
    IO (List (String × String)) := do
  let mut found : List (String × String) := []
  let mut current : Option (String × String) := none
  let ends := ["error:", "warning:", "info:", "trace:", "✔ ", "✖ ", "⚠ ",
    "Some required targets"]
  for line in output.splitOn "\n" do
    let isError := line.startsWith "error: " &&
      match ((line.drop 7).copy.splitOn ":") with
      | file :: no :: _ :: _ => file.endsWith ".lean" && no.isNat
      | _ => false
    if isError then
      if let some c := current then found := c :: found
      match (line.drop 7).copy.splitOn ":" with
      | file :: no :: _ =>
        let lines := (← IO.FS.readFile (work / file)).splitOn "\n" |>.toArray
        let name := (declarationAt lines no.toNat!).getD ""
        current := some (name, line)
      | _ => current := none
    else if ends.any (line.startsWith ·) then
      if let some c := current then found := c :: found
      current := none
    else if let some (n, t) := current then
      current := some (n, t ++ "\n" ++ line)
  if let some c := current then found := c :: found
  return found

/-- Build `body` as the library module `refuteModule`, importing `imports`
inside namespace `ns`. False if it doesn't compile; dies if it compiles but
the gate or leanchecker rejects it (a `sorry`, a new axiom). -/
def compiles (work : System.FilePath) (m : Mutant) (imports body : String) : IO Bool := do
  let root := work.parent.getD "."
  let (built, out) ← run root work s!"lake build {imports}"
  if built != 0 then die s!"'{m.name}': {imports} doesn't build:\n{out}"
  try
    IO.FS.writeFile (work / refuteFile)
      s!"import {imports}\n\nnamespace {m.ns}\n\n{body}\n\nend {m.ns}\n"
    let (code, _) ← run root work s!"lake build {refuteModule}"
    if code != 0 then return false
    let (gated, out) ← run root work s!"lake exe gate Nullius {refuteModule}"
    if gated != 0 then die s!"'{m.name}': the gate rejects the refutation module:\n{out}"
    let (checked, out) ← run root work s!"lake env leanchecker {refuteModule}"
    if checked != 0 then die s!"'{m.name}': leanchecker rejects the refutation module:\n{out}"
    return true
  finally
    if ← (work / refuteFile).pathExists then IO.FS.removeFile (work / refuteFile)

/-- The `i`th refutation, as a theorem so the gate sees its axioms. -/
def refutation (stmt proof : String) (i : Nat) : String :=
  s!"theorem mutantRefutation{i} : ¬ ({stmt}) :=\n  {proof}"

def main (args : List String) : IO UInt32 := do
  let root : System.FilePath ← match args with
    | [r] => pure r
    | _ => die "usage: mutants <empty scratch directory> (scripts/spec-mutants makes one and removes it)"
  let ms ← parse (← IO.FS.readFile "mutants.txt")
  if ms.isEmpty then die "no mutants"
  let work := root / "lean"
  let (code, out) ← run root "." s!"cp -R . '{work}'"
  if code != 0 then die s!"copy failed: {out}"
  let (code, out) ← run root work "lake build Nullius"
  if code != 0 then die s!"the unmutated copy doesn't build:\n{out}"
  for m in ms do
    if let some stmt := m.statement then
      let check := s!"theorem mutantStatement : {stmt} := by\n  first\n  | exact @{m.expect}\n  | (intros; apply {m.expect} <;> assumption)"
      unless ← compiles work m "Nullius" check do
        die s!"'{m.name}': {m.expect} doesn't prove the statement"
      for (r, i) in m.refutes.toList.zipIdx do
        if ← compiles work m m.imports (refutation stmt r i) then
          die s!"'{m.name}': refutation {i} compiles without the mutant"
  for m in ms do
    let mut originals : List (String × String) := []
    for e in m.edits do
      let path := work / e.file
      let current ← IO.FS.readFile path
      unless originals.any (·.1 == e.file) do
        originals := (e.file, current) :: originals
      if occurrences current e.old != 1 then
        die s!"'{m.name}': old text not found exactly once in {e.file}: {e.old}"
      IO.FS.writeFile path (current.replace e.old e.new)
    let how ← try
        let (code, output) ← run root work "lake build Nullius"
        if code == 0 then die s!"'{m.name}' survived: the build passed"
        match m.statement with
        | some stmt =>
          let body := "\n\n".intercalate
            (m.refutes.toList.zipIdx.map fun (r, i) => refutation stmt r i)
          if ← compiles work m m.imports body then pure "refuted"
          else die s!"'{m.name}': a refutation of {m.expect} doesn't compile under the mutant"
        | none =>
          let errors ← errorsByDeclaration work output
          if errors.any fun (n, t) => n == m.expect && (t.splitOn decideFalse).length > 1 then
            pure "decided false"
          else
            let names := (errors.map (·.1)).eraseDups
            die s!"'{m.name}': {m.expect} wasn't shown false by decide; errors in {names}:\n{output}"
      finally
        for (file, text) in originals do
          IO.FS.writeFile (work / file) text
    IO.println s!"mutants: '{m.name}': {m.expect} {how}"
  IO.println s!"mutants: ok ({ms.size} mutants, each shown to falsify its theorem)"
  return 0
