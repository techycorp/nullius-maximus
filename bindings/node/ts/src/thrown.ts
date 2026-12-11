// The texts made in JS about a thrown value (the archive's ts-wrapper plan,
// "Texts made in JS"): its cause, whether it is an assertion failure (Q79 b),
// and places read from the stack. Everything else in a report is the core's.
import { isAbsolute, relative } from "node:path";

import { isHandle, isNmax, strippedPath } from "./paths.js";

const UNSHOWABLE = "a thrown value that can't be shown";

type IsError = (value: unknown) => boolean;

/**
 * `Error.isError` (ES2026): true for an Error from any realm, never for a
 * look-alike. Node ships it from 24; without it every cause would read
 * UNSHOWABLE, so loading nmax refuses instead.
 */
const isError: IsError = (() => {
  const found = (Error as unknown as { isError?: unknown }).isError;
  if (typeof found !== "function") {
    throw new Error(`nmax needs Node 24 or later: it reads thrown values with Error.isError, which this Node (${process.version}) lacks`);
  }
  return found.bind(Error) as IsError;
})();

/** A thrown value as a clause sees it (Q79 b), with its cause. */
export type Thrown = { readonly assertion: boolean; readonly cause: string };

const nameOf = (value: object): unknown => {
  try {
    return (value as { name?: unknown }).name;
  } catch {
    return undefined;
  }
};

/** `<name>: <message>`, or the name alone when the message is empty. */
const named = (name: string, message: string): string => (message === "" ? name : `${name}: ${message}`);

/**
 * Q79 b: an assertion failure is a thrown non-null object whose `name` is
 * "AssertionError" (vitest's `expect`, chai, `node:assert`), from any realm.
 * Never `instanceof Error`. Anything else thrown inside a clause errors the run.
 * The cause is `<name>: <message>` for an Error or an AssertionError look-alike
 * (its message shown only when a string), `String(value)` otherwise. `name`
 * is read once, so a getter can't answer the two questions differently.
 */
export const thrownOf = (value: unknown): Thrown => {
  if (typeof value !== "object" || value === null) return { assertion: false, cause: shownValue(value) };
  const name = nameOf(value);
  const assertion = name === "AssertionError";
  try {
    if (isError(value)) return { assertion, cause: named(String(name), String((value as { message: unknown }).message)) };
    if (!assertion) return { assertion, cause: String(value) };
    const message = (value as { message?: unknown }).message;
    return { assertion, cause: named("AssertionError", typeof message === "string" ? message : "") };
  } catch {
    return { assertion, cause: UNSHOWABLE };
  }
};

const shownValue = (value: unknown): string => {
  try {
    return String(value);
  } catch {
    return UNSHOWABLE;
  }
};

/** A thrown value's cause (see `thrownOf`). */
export const causeOf = (value: unknown): string => thrownOf(value).cause;

/** Whether a thrown value is an assertion failure (see `thrownOf`). */
export const isAssertionError = (value: unknown): boolean => thrownOf(value).assertion;

type Frame = { readonly fn: string | undefined; readonly file: string; readonly line: string; readonly column: string };

/** A stack line's frame: `at <fn> (<loc>)` or `at <loc>`, `<loc>` being `<file>:<line>:<column>`. */
const frameOf = (line: string): Frame | undefined => {
  // The location is after the first " (": a path may hold parentheses too.
  const at = line.match(/^\s+at (?:(.*?) \((.+:\d+:\d+)\)|(?:async )?(.+:\d+:\d+))$/);
  const location = at?.[2] ?? at?.[3];
  const parts = location?.match(/^(.*):(\d+):(\d+)$/);
  if (parts?.[1] === undefined || parts[2] === undefined || parts[3] === undefined) return undefined;
  return { fn: at?.[1], file: strippedPath(parts[1]), line: parts[2], column: parts[3] };
};

/** A file as reports show it: relative to the working directory when inside it. */
const shown = (file: string): string => {
  const r = relative(process.cwd(), file);
  return r === "" || r.startsWith("..") || isAbsolute(r) ? file : r;
};

/** The first frame of `stack` in a file outside nmax (no `node:` internals, no `<anonymous>`). */
const firstOutside = (stack: string): Frame | undefined =>
  stack
    .split("\n")
    .map(frameOf)
    .find((f) => f !== undefined && isAbsolute(f.file) && !isNmax(f.file));

/** Where a thrown value was made: `<file>:<line>:<column>` of its stack's first frame outside nmax. */
export const placeOf = (value: unknown): string | undefined => {
  try {
    const stack = typeof value === "object" && value !== null ? (value as { stack?: unknown }).stack : undefined;
    const f = typeof stack === "string" ? firstOutside(stack) : undefined;
    return f === undefined ? undefined : `${shown(f.file)}:${f.line}:${f.column}`;
  } catch {
    return undefined;
  }
};

/** A frame line as a backtrace shows it: its file relative to the working directory when inside it. */
const shownFrame = (line: string, f: Frame | undefined): string => {
  if (f === undefined) return line.trim();
  const location = `${isAbsolute(f.file) ? shown(f.file) : f.file}:${f.line}:${f.column}`;
  return f.fn === undefined ? `at ${location}` : `at ${f.fn} (${location})`;
};

/**
 * A thrown value's backtrace: its stack's frames from the top down to the
 * first of nmax's runner frames (the code that called the factory, the
 * body or the dispose), the run handle's frames skipped. Undefined when
 * no frame is left.
 */
export const backtraceOf = (value: unknown): string | undefined => {
  try {
    const stack = typeof value === "object" && value !== null ? (value as { stack?: unknown }).stack : undefined;
    if (typeof stack !== "string") return undefined;
    const lines = stack.split("\n").filter((l) => /^\s+at /.test(l));
    const frames = lines.map((l) => ({ line: l, frame: frameOf(l) }));
    const isRunner = (f: Frame | undefined): boolean => f !== undefined && isNmax(f.file) && !isHandle(f.file);
    const end = frames.findIndex((x) => isRunner(x.frame));
    const kept = (end === -1 ? frames : frames.slice(0, end))
      .filter((x) => x.frame === undefined || !isHandle(x.frame.file))
      .map((x) => shownFrame(x.line, x.frame));
    return kept.length === 0 ? undefined : kept.join("\n");
  } catch {
    return undefined;
  }
};

/** An assertion's site: `<file>:<line>` of the first frame outside nmax that called into it. */
export const siteHere = (): string | undefined => {
  const limit = Error.stackTraceLimit;
  Error.stackTraceLimit = 64;
  try {
    const f = firstOutside(new Error().stack ?? "");
    return f === undefined ? undefined : `${shown(f.file)}:${f.line}`;
  } finally {
    Error.stackTraceLimit = limit;
  }
};
