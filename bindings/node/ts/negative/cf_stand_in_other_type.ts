// expect-at: 7:25
// expect-code: TS2322
// expect-text: Type '{ now: () => number; }' is not assignable to type 'Awaitable<Geo>'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

standIn(GEO, "f", () => ({ now: () => 0 }));
