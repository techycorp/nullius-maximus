// expect-at: 8:5
// expect-code: TS2339
// expect-text: Property 'clause' does not exist on type 'StatementRun'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "a toy", version: "any", control: "none", failsIf: [zero] }, (g, t) => {
  t.clause("A", () => g.geocode("x"));
});
