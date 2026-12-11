import Nullius.Fixture

/-!
`lake exe fixtures <dir>` writes the fixtures (`Nullius.Fixture`) into
`<dir>`: `validate.json` and `verdict.json`. It only writes the strings.
-/

def main (args : List String) : IO UInt32 := do
  match args with
  | [dir] =>
    IO.FS.createDirAll dir
    IO.FS.writeFile (System.FilePath.mk dir / "validate.json") Nullius.Model.validateFile
    IO.FS.writeFile (System.FilePath.mk dir / "verdict.json") Nullius.Model.verdictFile
    return 0
  | _ =>
    IO.eprintln "usage: fixtures <dir>"
    return 2
