// expect-at: 7:93
// expect-code: TS2769
// expect-text: Type '"A"' is not assignable to type '"B"'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { clauses: { A: "a", B: "b" }, scope: "a toy", version: "any", needs: { A: ["A"] }, control: "none", failsIf: { A: [zero], B: [ok] } }, () => {});
