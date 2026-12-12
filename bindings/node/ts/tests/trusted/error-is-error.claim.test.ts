// Claim:    `Error.isError` is a function that is true for an Error made in
//           this realm or in another (a `node:vm` context), and false for a
//           plain object carrying an Error's `name`, `message` and `stack`.
// Scope:    Node 26.13.0, darwin-arm64 (macOS 15), and linux-x64 and
//           linux-arm64 (ubuntu-24.04, glibc 2.39) on a green CI run, reds
//           seen on darwin-arm64 (Q110 a), under vitest 5.1.0's `forks` pool.
// Relied on by: `causeOf` (ts/src/thrown.ts), the "Texts made in JS": a
//           thrown Error's cause is `<name>: <message>`, anything else's
//           `String(value)`, without `instanceof Error` (errors from another
//           realm count).
// Fails if: the runtime has no `Error.isError` (Node before 24: causeOf
//           would throw, and every cause read "a thrown value that can't be
//           shown"), or it duck-types (a look-alike shown as `<name>:
//           <message>`), or it is realm-bound like `instanceof` (another
//           realm's SyntaxError shown as "SyntaxError: x" only by luck of
//           String()).
// Control:  `instanceof Error` is false for the other realm's error, so the
//           realm case can tell the two apart.
// Seen red (2026-12-08): each assertion run against a stand-in
//           `isError = (v) => typeof v === "object" && v !== null && "message"
//           in v` (the look-alike assertion: "expected true to be false") and
//           against `(v) => v instanceof Error` (the other-realm assertion:
//           "expected false to be true").
import { runInNewContext } from "node:vm";

import { describe, expect, it } from "vitest";

const isError = (Error as unknown as { isError?: unknown }).isError;

describe("Error.isError", () => {
  it("Error.isError must be true for an Error of any realm and false for a look-alike", () => {
    expect(typeof isError).toBe("function");
    const check = isError as (v: unknown) => boolean;
    const foreign: unknown = runInNewContext("new SyntaxError('x')");
    expect(foreign instanceof Error).toBe(false);
    expect(check(new TypeError("x"))).toBe(true);
    expect(check(foreign)).toBe(true);
    expect(check({ name: "Error", message: "x", stack: "Error: x\n    at f (a.js:1:1)" })).toBe(false);
  });
});
