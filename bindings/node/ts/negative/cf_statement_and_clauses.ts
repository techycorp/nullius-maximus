// expect-at: 7:19
// expect-code: TS2769
// expect-text: Type 'string' is not assignable to type 'undefined'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", clauses: { A: "a" }, scope: "a toy", version: "any", control: "none", failsIf: { A: [zero] } }, () => {});
