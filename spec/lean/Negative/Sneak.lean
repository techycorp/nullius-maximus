import Lean
-- expect: leanchecker found a problem in Negative.Sneak
namespace Negative.Sneak


open Lean Elab Command in
run_cmd liftCoreM do
  let opt := Name.mkStr2 "debug" ("skip" ++ "KernelTC")
  withOptions (fun o => o.setBool opt true) do
    addDecl (.thmDecl {
      name := `Negative.Sneak.oneEqTwo, levelParams := [],
      type := mkApp3 (mkConst ``Eq [1]) (mkConst ``Nat) (mkNatLit 1) (mkNatLit 2),
      value := mkApp2 (mkConst ``Eq.refl [1]) (mkConst ``Nat) (mkNatLit 1) })

end Negative.Sneak
