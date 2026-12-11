// expect-at: 8:21
// expect-code: TS2322
// expect-text: Type 'Promise<string>' is not assignable to type 'never'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "a toy", version: "any", control: "none", failsIf: [zero] }, (g, t) => {
  t.asserting(() => Promise.resolve(g.geocode("x")));
});
