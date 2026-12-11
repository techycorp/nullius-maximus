// The test addon's loader (support/test-addon.ts) refuses a test addon from
// another build than the shipped one's build.json: scripts/build-addon.mjs
// builds the test addon second, so a failed second build would otherwise
// leave an old one that loads without complaint.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { describe, expect, it, onTestFinished } from "vitest";

import { BUILD_JSON_PATH, TEST_ADDON_PATH, loadTestAddon } from "../support/test-addon.js";

type Build = { readonly version: string; readonly commit: string };

const BUILD = JSON.parse(readFileSync(BUILD_JSON_PATH, "utf8")) as Build;

/** A build.json in a temp dir, the real one's fields with `overrides`. */
const makeBuildJson = (overrides: Partial<Build>): string => {
  const dir = mkdtempSync(join(tmpdir(), "nmax-test-addon-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  const path = join(dir, "build.json");
  writeFileSync(path, JSON.stringify({ ...BUILD, ...overrides }));
  return path;
};

describe("the test addon's loader", () => {
  it("loadTestAddon must load a test addon from build.json's build", () => {
    const addon = loadTestAddon(TEST_ADDON_PATH, makeBuildJson({}));
    expect(addon.version()).toStrictEqual({ version: BUILD.version, commit: BUILD.commit });
  });

  it.each([
    { field: "commit", overrides: { commit: "0000000000000000000000000000000000000000" } },
    { field: "version", overrides: { version: "0.0.0-stale" } },
  ])("loadTestAddon must refuse a test addon whose $field differs from build.json's", ({ field, overrides }) => {
    expect(() => loadTestAddon(TEST_ADDON_PATH, makeBuildJson(overrides))).toThrow(
      `nmax's test addon ${TEST_ADDON_PATH} has ${field} ${BUILD[field as keyof Build]}, but build.json records ${overrides[field as keyof typeof overrides]}: a stale test addon; run scripts/build-addon.mjs`,
    );
  });
});
