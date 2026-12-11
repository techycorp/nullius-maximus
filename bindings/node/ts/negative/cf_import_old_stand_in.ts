// expect-at: 4:10
// expect-code: TS2305
// expect-text: has no exported member 'fake'
import { fake } from "../src/index.js";

export const old = fake;
