// expect-at: 7:17
// expect-code: TS2769
// expect-text: Property 'scope' is missing in type
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", version: "any", control: "none", failsIf: [zero] }, () => {});
