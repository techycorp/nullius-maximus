#!/usr/bin/env node
// The real tier, guarded (the plan's real-tier guard); see ts/src/guard.ts.
import { guard } from "../guard.js";
import { cleanUpOnSignals } from "../vitest-cli.js";

cleanUpOnSignals("nmax-real-guard");
process.exitCode = await guard(process.argv.slice(2), process.cwd());
