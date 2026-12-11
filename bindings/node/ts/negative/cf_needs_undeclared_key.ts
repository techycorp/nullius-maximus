// expect-at: 7:89
// expect-code: TS2769
// expect-text: Object literal may only specify known properties, and 'C' does not exist
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { clauses: { A: "a", B: "b" }, scope: "a toy", version: "any", needs: { C: ["A"] }, control: "none", failsIf: { A: [zero], B: [ok] } }, () => {});
