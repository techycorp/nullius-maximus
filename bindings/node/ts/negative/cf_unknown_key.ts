// expect-at: 7:101
// expect-code: TS2769
// expect-text: 'fails_if' does not exist in type 'StatementOptions<Geo>'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

claim(GEO, "c", { statement: "s", scope: "a toy", version: "any", control: "none", failsIf: [zero], fails_if: [ok] }, () => {});
