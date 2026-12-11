import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { binding } from "../../src/native.js";

const json = (relative: string): Record<string, unknown> =>
  JSON.parse(readFileSync(new URL(relative, import.meta.url), "utf8")) as Record<string, unknown>;

describe("the addon version", () => {
  it("version() must return package.json's version and the commit build.json records", () => {
    const pkg = json("../../../package.json");
    const build = json("../../native/build.json");
    expect(pkg.version).toMatch(/^\d+\.\d+\.\d+$/);
    expect(build.commit).toMatch(/^[0-9a-f]{40}(-dirty)?$/);
    expect(build.version).toBe(pkg.version);
    expect(binding.version()).toEqual({ version: pkg.version, commit: build.commit });
  });
});
