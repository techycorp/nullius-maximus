#!/usr/bin/env node
// The assumption ratchet for vitest (writer's call 16); see ts/src/ratchet.ts.
import { ratchet } from "../ratchet.js";
import { cleanUpOnSignals } from "../vitest-cli.js";

cleanUpOnSignals("nmax-ratchet");
process.exitCode = await ratchet(process.argv.slice(2), process.cwd());
