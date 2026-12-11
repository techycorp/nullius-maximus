// expect-at: 7:1
// expect-code: TS2769
// expect-text: Property 'A' is missing in type 'StandIn<Geo>[]'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { clauses: { A: "a" }, scope: "a toy", version: "any", control: "none", failsIf: [zero] }, () => {});
