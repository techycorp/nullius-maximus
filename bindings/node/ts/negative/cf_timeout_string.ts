// expect-at: 7:97
// expect-code: TS2769
// expect-text: Type 'string' is not assignable to type 'number'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "x", version: "any", control: "none", failsIf: [zero], timeout: "30s" }, () => {});
