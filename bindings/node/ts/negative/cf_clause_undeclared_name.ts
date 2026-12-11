// expect-at: 8:12
// expect-code: TS2345
// expect-text: Argument of type '"TYPO"' is not assignable to parameter of type '"A"'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { clauses: { A: "a" }, scope: "a toy", version: "any", control: "none", failsIf: { A: [zero] } }, (g, t) => {
  t.clause("TYPO", () => g.geocode("x"));
});
