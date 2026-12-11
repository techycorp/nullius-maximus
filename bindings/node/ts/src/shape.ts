// A declaration's arguments as found, classified for the binding's checks
// (nmax_core::bind, through bindings/node). Types are erased, so any JS value can
// arrive: each is passed as what it is, and the binding words every
// refusal. Nothing here decides a rule.
import type * as Binding from "../native/binding.js";
import { recordOf } from "./records.js";

type Entries = readonly (readonly [string, unknown])[];

/** How a refusal names a JS value that isn't what its position takes. */
export const found = (value: unknown): string => {
  if (value === null) return "null";
  if (value === undefined) return "undefined";
  if (Array.isArray(value)) return "an array";
  if (typeof value === "string") return `the string ${JSON.stringify(value)}`;
  if (typeof value === "object") return "an object";
  return `a ${typeof value}`;
};

const isObject = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const isList = (value: unknown): value is readonly unknown[] => Array.isArray(value);

const isText = (value: unknown): value is string => typeof value === "string";

export const text = (value: unknown): Binding.Text =>
  value === undefined
    ? { kind: "absent" }
    : isText(value)
      ? { kind: "given", text: value }
      : { kind: "other", found: found(value) };

export const millis = (value: unknown): Binding.Millis =>
  value === undefined
    ? { kind: "absent" }
    : typeof value === "number"
      ? { kind: "given", ms: value, text: String(value) }
      : { kind: "other", found: found(value) };

export const callable = (value: unknown): Binding.Callable =>
  value === undefined
    ? { kind: "absent" }
    : typeof value === "function"
      ? { kind: "function" }
      : { kind: "other", found: found(value) };

export const options = (value: unknown): Binding.Options =>
  value === undefined
    ? { kind: "absent" }
    : isObject(value)
      ? { kind: "given", keys: Object.keys(value) }
      : { kind: "other", found: found(value) };

/** A value given where a declaration belongs: what nmax made it as, or what it is. */
export const ref = (value: unknown): Binding.Ref => {
  const record = recordOf(value);
  switch (record?.kind) {
    case "subject":
      return { kind: "subject", label: record.about };
    case "standIn":
    case "perturbation":
    case "claim":
    case "assumption":
    case "source":
      return { kind: record.kind, label: record.id };
    default:
      return { kind: "other", label: found(value) };
  }
};

export const refs = (value: unknown): Binding.Refs =>
  value === undefined
    ? { kind: "absent" }
    : isList(value)
      ? { kind: "given", refs: value.map(ref) }
      : { kind: "other", found: found(value) };

/** The first entry whose value fails `fits`, named for a refusal. */
const misfit = (entries: Entries, fits: (value: unknown) => boolean): string | undefined => {
  const bad = entries.find(([, value]) => !fits(value));
  return bad === undefined ? undefined : `an object whose \`${bad[0]}\` is ${found(bad[1])}`;
};

const isNameList = (value: unknown): value is readonly string[] => isList(value) && value.every(isText);

export const clauses = (value: unknown): Binding.ClausesValue =>
  value === undefined
    ? { kind: "absent" }
    : isObject(value)
      ? { kind: "given", clauses: Object.entries(value).map(([name, t]) => ({ name, text: text(t) })) }
      : { kind: "other", found: found(value) };

export const needs = (value: unknown): Binding.NeedsValue => {
  if (value === undefined) return { kind: "absent" };
  if (!isObject(value)) return { kind: "other", found: found(value) };
  const entries = Object.entries(value);
  const bad = misfit(entries, isNameList);
  return bad !== undefined
    ? { kind: "other", found: bad }
    : { kind: "given", entries: entries.map(([clause, list]) => ({ clause, needs: [...(list as string[])] })) };
};

export const failsIf = (value: unknown): Binding.FailsIfValue => {
  if (value === undefined) return { kind: "absent" };
  if (isList(value)) return { kind: "flat", refs: value.map(ref) };
  if (!isObject(value)) return { kind: "other", found: found(value) };
  const entries = Object.entries(value);
  const bad = misfit(entries, isList);
  return bad !== undefined
    ? { kind: "other", found: bad }
    : { kind: "keyed", entries: entries.map(([clause, list]) => ({ clause, refs: (list as unknown[]).map(ref) })) };
};

export const control = (value: unknown): Binding.ControlValue =>
  value === undefined ? { kind: "absent" } : value === "none" ? { kind: "none" } : { kind: "given", control: ref(value) };

export const version = (value: unknown): Binding.VersionValue => {
  if (value === undefined) return { kind: "absent" };
  if (value === "any") return { kind: "any" };
  if (isText(value)) return { kind: "range", text: value };
  const record = recordOf(value);
  if (record?.kind !== "exact") return { kind: "other", found: found(value) };
  const bad = record.values.findIndex((v) => !isText(v));
  return bad < 0
    ? { kind: "exact", values: [...(record.values as string[])] }
    : { kind: "other", found: `exact(…) with ${found(record.values[bad])}` };
};

/** One source as found: an object's keys, `url` and `quote`, or what it is. */
const source = (value: unknown): Binding.SourceValue =>
  isObject(value)
    ? { kind: "given", keys: Object.keys(value), url: text(value.url), quote: text(value.quote) }
    : { kind: "other", found: found(value) };

export const sources = (value: unknown): Binding.SourcesValue =>
  value === undefined
    ? { kind: "absent" }
    : isList(value)
      ? { kind: "given", sources: value.map(source) }
      : { kind: "other", found: found(value) };
