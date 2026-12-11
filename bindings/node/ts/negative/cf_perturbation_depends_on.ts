// expect-at: 7:40
// expect-code: TS2554
// expect-text: Expected 3 arguments, but got 4
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

perturbation(GEO, "p", (real) => real, { dependsOn: [stateless] });
