// The binding's report texts around `validate` and `judge`: the announce
// line and a red claim's message (the header, the failure, the block of
// runs), worded by the core.
import { describe, expect, it } from "vitest";

import { type Binding, binding } from "../../src/native.js";

const header = (overrides: Partial<Binding.Header> = {}): Binding.Header => ({
  stated: { kind: "statement", statement: "geocoding a known address returns OK" },
  scope: "a toy geocoder in this process: no network",
  version: { kind: "any" },
  dependsOn: [],
  ...overrides,
});

const FAILURE = "the claim's evidence doesn't hold:\n  wrong-world stand-in w: needs an assertion failure, got a pass";

/** A failure's text with the header's version field as declared. */
const declared = (text: string): Binding.FailureText => ({ text, versionField: { kind: "declared" } });

describe("announce", () => {
  it.each([
    { run: { kind: "faithful", world: "f" }, line: "nmax: geo_c: faithful stand-in f" },
    { run: { kind: "wrongWorld", world: "w" }, line: "nmax: geo_c: wrong-world stand-in w" },
    { run: { kind: "unreachable", about: "geo" }, line: "nmax: geo_c: unreachable stand-in of geo" },
  ] satisfies { run: Binding.RunId; line: string }[])("announce must name the run $line", ({ run, line }) => {
    expect(binding.announce("geo_c", run)).toBe(line);
  });
});

describe("redText", () => {
  it("redText must give the statement, its scope and version, the failure, then the block", () => {
    expect(binding.redText(header(), declared(FAILURE), "nmax: geo_c: runs\n  faithful stand-in f: a pass")).toBe(
      [
        "geocoding a known address returns OK",
        "  scope: a toy geocoder in this process: no network",
        "  version: any",
        "the claim's evidence doesn't hold:",
        "  wrong-world stand-in w: needs an assertion failure, got a pass",
        "nmax: geo_c: runs",
        "  faithful stand-in f: a pass",
      ].join("\n"),
    );
  });

  it("redText must leave the block out when no run happened", () => {
    expect(binding.redText(header(), declared("the neighbourhood is invalid"))).toBe(
      "geocoding a known address returns OK\n  scope: a toy geocoder in this process: no network\n  version: any\nthe neighbourhood is invalid",
    );
  });

  it("redText must give each clause's line, a range, exact values and each dependency", () => {
    const text = binding.redText(
      header({
        stated: {
          kind: "clauses",
          clauses: [
            { name: "K", text: "one" },
            { name: "J", text: "two" },
          ],
        },
        version: { kind: "range", text: ">=1.2, <2" },
        dependsOn: [{ id: "answers_are_stateless", statement: "the geocoder keeps no state" }],
      }),
      declared("f"),
    );
    expect(text).toBe(
      [
        "K: one",
        "J: two",
        "  scope: a toy geocoder in this process: no network",
        "  version: >=1.2, <2",
        "  depends on assumption answers_are_stateless: the geocoder keeps no state",
        "f",
      ].join("\n"),
    );
    expect(binding.redText(header({ version: { kind: "exact", values: ["sha256:0a1b2c3d", "2001-02-03"] } }), declared("f"))).toContain(
      '\n  version: exact("sha256:0a1b2c3d", "2001-02-03")\n',
    );
  });

  it("redText must write an observed version field in place of the declared one, the rest unchanged", () => {
    const failure = "the version check failed:\n  geo is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version";
    const text = binding.redText(
      header({ version: { kind: "range", text: "=2.1.339" } }),
      { text: failure, versionField: { kind: "observed", text: "=2.1.339 (geo is 2.1.340)" } },
      "nmax: geo_c: runs",
    );
    expect(text).toBe(
      [
        "geocoding a known address returns OK",
        "  scope: a toy geocoder in this process: no network",
        "  version: =2.1.339 (geo is 2.1.340)",
        failure,
        "nmax: geo_c: runs",
      ].join("\n"),
    );
  });
});
