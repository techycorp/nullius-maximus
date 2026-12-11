// expect-at: 8:103
// expect-code: TS2322
// expect-text: Type 'number' is not assignable to type 'string | Promise<string>'
import { subject } from "../src/index.js";

type Svc = { readonly status: number };

subject<Svc>({ about: "toy:svc", real: () => ({ status: 200 }), unreachable: () => ({ status: 503 }), versionProbe: () => 2 });
