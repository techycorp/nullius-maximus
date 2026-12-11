import Gate.Rules

/-!
`lake exe gate <prefix> <module>...` loads the compiled modules as data and
fails if any declaration in a module under `<prefix>` breaks the gate's
rules (`Gate.Rules`). It prints the number of declarations checked.
-/

open Lean

def main (args : List String) : IO UInt32 := do
  match args with
  | pre :: mods@(_ :: _) =>
    initSearchPath (← findSysroot)
    let imports := mods.toArray.map fun m => ({ module := m.toName } : Import)
    let env ← importModules imports {}
    let (bad, checked) := Nullius.Gate.violations env pre.toName
    if checked == 0 then
      IO.eprintln s!"gate: no declarations found under {pre}"
      return 1
    if bad.isEmpty then
      IO.println s!"gate: ok, {checked} declarations checked under {pre}"
      return 0
    for b in bad do IO.eprintln s!"gate: {b}"
    return 1
  | _ =>
    IO.eprintln "usage: gate <prefix> <module>..."
    return 2
