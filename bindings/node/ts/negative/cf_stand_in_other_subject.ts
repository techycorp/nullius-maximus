// expect-at: 7:94
// expect-code: TS2769
// expect-text: Type 'StandIn<Clock>' is not assignable to type 'WrongWorld<Geo>'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "a toy", version: "any", control: "none", failsIf: [frozen] }, () => {});
