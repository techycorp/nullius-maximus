// expect-at: 7:66
// expect-code: TS2739
// expect-text: Type 'Claim<Geo>' is missing the following properties from type 'Assumption'
import { claim, standIn, perturbation } from "../src/index.js";
import { answersOk, both, CLOCK, faithful, frozen, GEO, known, ok, stateless, zero } from "./support.js";

standIn(GEO, "f", () => ({ geocode: () => "OK" }), { dependsOn: [known] });
