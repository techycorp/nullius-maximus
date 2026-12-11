// The build record scripts/build-addon.mjs writes, ts/native/build.json,
// names the platform it built for (the archive's linux-gate plan, F2;
// Q119 a): the loader refuses a build recorded for another platform.
import { readFileSync } from "node:fs";

import { expect, it } from "vitest";

import { targetFor } from "../../src/platform.js";
import { BUILD_JSON_PATH } from "../support/test-addon.js";

it("build-addon must record the platform it built for in build.json", () => {
  const picked = targetFor({ platform: process.platform, arch: process.arch });
  expect(picked.ok).toBe(true);
  const record = picked.ok ? picked.value.record : "";
  expect(record).toBe(`${process.platform}-${process.arch}`);
  const build = JSON.parse(readFileSync(BUILD_JSON_PATH, "utf8")) as Record<string, unknown>;
  expect(build.platform).toBe(record);
});
