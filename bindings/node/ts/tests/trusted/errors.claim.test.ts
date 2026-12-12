// Claim:    a `#[napi]` function returning `Err(napi::Error::from_reason(m))`
//           throws, in Node and in Bun, an `Error` whose message is exactly
//           m.
// Scope:    Node 26.13.0, and Bun 1.4.4 in the Bun suite, on darwin-arm64
//           (macOS 15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc
//           2.39) on a green CI run, reds seen on darwin-arm64 (Q110 a),
//           vitest 5.1.0's `forks` pool, napi 3.17.0 / napi-derive 3.8.0; the
//           binding's run-table refusal.
// Relied on by: every binding call that refuses its input (the run table's
//           repeated row, a control run without its control): the JS side
//           sees a thrown Error, never a value it might take for a result.
// Fails if: napi-rs hands the error back as a value, wraps or prefixes the
//           message, or throws something that isn't an Error.
// Control:  the same call with the row given once returns a verdict.
// Seen red (2026-12-08), each clause against a binding standing in for its
//           wrong world: the refusal returned as a verdict's reason (the
//           instanceof Error assertion failed); the message prefixed with
//           "binding: " (the message assertion failed). napi-rs itself
//           wrapping the message isn't reachable without changing napi-rs.
//           Under Bun (2026-12-08), the same two: the refusal returned as a
//           value ("expected undefined to be an instance of Error"); the
//           prefix ("expected 'binding: nmax: run table: …' to be …").
import { describe, expect, it } from "vitest";

import { type Binding, binding } from "../../src/native.js";

const ROW: Binding.RealRow = { claim: "c0", clause: "k0", outcome: "pass" };
const table = (real: Binding.RealRow[]): Binding.RunTable => ({ standIn: [], unreachable: [], real, ctl: [], proc: [] });
const CLAIM: Binding.ModelClaim = {
  kind: "raw",
  claim: { id: "c0", about: "a0", clauses: ["k0"], needs: [], evidence: { kind: "source" } },
};

describe("a Rust error", () => {
  it("a Rust error must arrive in JS as a thrown Error with exactly its message", () => {
    expect(binding.verdictTable(table([ROW]), CLAIM, "real")).toStrictEqual({ green: true, reasons: [] });
    let thrown: unknown;
    try {
      binding.verdictTable(table([ROW, ROW]), CLAIM, "real");
    } catch (e) {
      thrown = e;
    }
    expect(thrown).toBeInstanceOf(Error);
    expect((thrown as Error).message).toBe("nmax: run table: real row claim c0, clause k0 given twice");
  });
});
