// expect-at: 7:67
// expect-code: TS2769
// expect-text: Type '"perturbation"' is not assignable to type '"claim"'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "a toy", version: "any", control: answersOk, failsIf: [zero] }, () => {});
