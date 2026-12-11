// expect-at: 7:107
// expect-code: TS2739
// expect-text: is missing the following properties from type 'Assumption'
import { source } from "../src/index.js";
import { known } from "./support.js";

source("s", { about: "toy:docs", statement: "s", scope: "a toy", version: "any", sources: [], dependsOn: [known] });
