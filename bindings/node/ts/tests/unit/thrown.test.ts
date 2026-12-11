// The texts made in JS (the archive's ts-wrapper plan, "Texts made in
// JS"): a thrown value's cause, whether it is an assertion failure (Q79 b),
// a run's place and an assertion's site, read from the stack.
import assert from "node:assert";
import { runInNewContext } from "node:vm";

import { describe, expect, it } from "vitest";

import { causeOf, isAssertionError, placeOf, siteHere } from "../../src/thrown.js";

const thrownBy = (f: () => unknown): unknown => {
  try {
    f();
  } catch (e) {
    return e;
  }
  throw new Error("nothing thrown");
};

const unshowable = new Proxy(
  {},
  {
    get: () => {
      throw new Error("no");
    },
  },
);

describe("causeOf", () => {
  it.each([
    { what: "an Error", value: new TypeError("x is undefined"), cause: "TypeError: x is undefined" },
    { what: "an Error with no message", value: new RangeError(), cause: "RangeError" },
    { what: "an Error from another realm", value: runInNewContext("new SyntaxError('bad json')"), cause: "SyntaxError: bad json" },
    { what: "a string", value: "x", cause: "x" },
    { what: "undefined", value: undefined, cause: "undefined" },
    { what: "null", value: null, cause: "null" },
    { what: "a number", value: 42, cause: "42" },
    { what: "a plain object", value: { a: 1 }, cause: "[object Object]" },
    { what: "an object with no prototype", value: Object.create(null), cause: "a thrown value that can't be shown" },
    { what: "a proxy whose reads throw", value: unshowable, cause: "a thrown value that can't be shown" },
  ])("causeOf must show $what", ({ value, cause }) => {
    expect(causeOf(value)).toBe(cause);
  });

  it.each([
    { what: "a look-alike AssertionError", value: { name: "AssertionError", message: "expected 1 to be 2" }, cause: "AssertionError: expected 1 to be 2" },
    { what: "a look-alike AssertionError with no message", value: { name: "AssertionError" }, cause: "AssertionError" },
  ])("causeOf must show $what by its name and message", ({ value, cause }) => {
    expect(causeOf(value)).toBe(cause);
  });

  it("causeOf must read a look-alike AssertionError's name once", () => {
    let reads = 0;
    const value = {
      get name() {
        reads += 1;
        return reads === 1 ? "AssertionError" : "Other";
      },
      message: "m",
    };
    expect(causeOf(value)).toBe("AssertionError: m");
    expect(reads).toBe(1);
  });

  it("causeOf must name an assertion error and keep its message", () => {
    expect(causeOf(thrownBy(() => expect(1).toBe(2)))).toBe("AssertionError: expected 1 to be 2 // Object.is equality");
  });
});

describe("isAssertionError", () => {
  it.each([
    { what: "vitest's expect", value: thrownBy(() => expect(1).toBe(2)), is: true },
    { what: "node:assert", value: thrownBy(() => assert.ok(false)), is: true },
    { what: "an object named AssertionError from another realm", value: runInNewContext("({ name: 'AssertionError' })"), is: true },
    { what: "an Error", value: new Error("x"), is: false },
    { what: "a TypeError", value: new TypeError("x"), is: false },
    { what: "the string AssertionError", value: "AssertionError", is: false },
    { what: "null", value: null, is: false },
    { what: "a proxy whose reads throw", value: unshowable, is: false },
  ])("isAssertionError must tell $what ($is)", ({ value, is }) => {
    expect(isAssertionError(value)).toBe(is);
  });
});

describe("placeOf and siteHere", () => {
  it("placeOf must give the file, line and column where an error was made, relative to the working directory", () => {
    const e = new Error("here"); const line = Number(new Error().stack?.split("\n")[1]?.match(/:(\d+):\d+\)?$/)?.[1]);
    expect(line).toBeGreaterThan(0);
    expect(placeOf(e)).toBe(`ts/tests/unit/thrown.test.ts:${line}:15`);
  });

  it("placeOf must give nothing for a value with no stack", () => {
    expect(placeOf("x")).toBeUndefined();
    expect(placeOf({ stack: "no frames here" })).toBeUndefined();
    expect(placeOf(unshowable)).toBeUndefined();
  });

  it("placeOf must skip frames with no file and nmax's own frames", () => {
    const stack = [
      "Error: x",
      "    at JSON.parse (<anonymous>)",
      `    at check (${process.cwd()}/ts/src/declare.ts:10:3)`,
      "    at node:internal/process/task_queues:105:5",
      `    at async file://${process.cwd()}/tests/a.test.ts?vitest=17:4:9`,
    ].join("\n");
    expect(placeOf({ stack })).toBe("tests/a.test.ts:4:9");
  });

  it("placeOf must keep a frame whose path holds parentheses", () => {
    const stack = ["Error: x", `    at check (${process.cwd()}/tests/a (copy)/b.test.ts:4:9)`].join("\n");
    expect(placeOf({ stack })).toBe("tests/a (copy)/b.test.ts:4:9");
  });

  it("siteHere must give the file and line of its caller's caller outside nmax", () => {
    const site = siteHere(); const line = Number(new Error().stack?.split("\n")[1]?.match(/:(\d+):\d+\)?$/)?.[1]);
    expect(site).toBe(`ts/tests/unit/thrown.test.ts:${line}`);
  });
});
