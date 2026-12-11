// expect-at: 6:82
// expect-code: TS2322
// expect-text: Type '{ A: string; }' is not assignable to type 'undefined'
import { source } from "../src/index.js";

source("s", { about: "toy:docs", statement: "s", scope: "a toy", version: "any", clauses: { A: "a" }, sources: [] });
