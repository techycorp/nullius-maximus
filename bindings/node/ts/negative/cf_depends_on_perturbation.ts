// expect-at: 7:79
// expect-code: TS2769
// expect-text: Type 'Perturbation<Geo>' is missing the following properties from type 'Assumption'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "a toy", version: "any", dependsOn: [answersOk], control: "none", failsIf: [zero] }, () => {});
