// expect-at: 7:1
// expect-code: TS2769
// expect-text: 'A' does not exist in type 'readonly WrongWorld<Geo>[]'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "a toy", version: "any", control: "none", failsIf: { A: [zero] } }, () => {});
