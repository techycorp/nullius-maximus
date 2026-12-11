// expect-at: 8:5
// expect-code: TS2339
// expect-text: Property 'asserting' does not exist on type 'ClausesRun<"A">'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { clauses: { A: "a" }, scope: "a toy", version: "any", control: "none", failsIf: { A: [zero] } }, (g, t) => {
  t.asserting(() => g.geocode("x"));
});
