// expect-at: 7:97
// expect-code: TS2769
// expect-text: Property 'B' is missing in type '{ A: StandIn<Geo>[]; }'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { clauses: { A: "a", B: "b" }, scope: "a toy", version: "any", control: "none", failsIf: { A: [zero] } }, () => {});
