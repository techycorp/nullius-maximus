// package.json's license and author (the archive's going-public plan,
// "LICENSE and metadata"): MIT, held by TechyCorp.
import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const manifest: unknown = JSON.parse(readFileSync(new URL("../../../package.json", import.meta.url), "utf8"));

function field(name: string): unknown {
  expect(manifest).toBeTypeOf("object");
  return (manifest as Record<string, unknown>)[name];
}

describe("package.json", () => {
  it("must name the MIT license", () => {
    expect(field("license")).toBe("MIT");
  });

  it("must name TechyCorp as the author", () => {
    expect(field("author")).toBe("TechyCorp");
  });
});
