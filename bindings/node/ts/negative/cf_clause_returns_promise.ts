// expect-at: 8:29
// expect-code: TS2322
// expect-text: Type 'Promise<string>' is not assignable to type 'never'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { clauses: { A: "a" }, scope: "a toy", version: "any", control: "none", failsIf: { A: [zero] } }, (g, t) => {
  t.clause("A", async () => g.geocode("x"));
});
