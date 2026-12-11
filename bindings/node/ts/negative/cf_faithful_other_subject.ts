// expect-at: 7:95
// expect-code: TS2769
// expect-text: Property 'now' is missing in type 'Geo' but required in type 'Clock'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "a toy", version: "any", control: "none", faithful: [frozen], failsIf: [zero] }, () => {});
