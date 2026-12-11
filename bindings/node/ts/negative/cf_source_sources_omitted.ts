// expect-at: 6:13
// expect-code: TS2345
// expect-text: Property 'sources' is missing in type
import { source } from "../src/index.js";

source("s", { about: "toy:docs", statement: "s", scope: "a toy", version: "any" });
