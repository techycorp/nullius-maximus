// expect-at: 7:69
// expect-code: TS2769
// expect-text: Property 'geocode' is missing in type 'Clock' but required in type 'Geo'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(CLOCK, "c", { statement: "s", scope: "a toy", version: "any", control: known, failsIf: [frozen] }, () => {});
