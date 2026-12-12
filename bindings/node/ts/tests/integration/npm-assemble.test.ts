// scripts/npm-assemble.mjs (P2's plan, 2.3): the release's node-pack stages
// the main package with a package.json that depends on each platform package
// at exactly the main package's version, as optional dependencies, so npm
// installs only the one for the platform it runs on. The committed
// package.json carries none: a dependency on an unpublished version breaks
// `bun install --frozen-lockfile`.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, it, onTestFinished } from "vitest";

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const script = join(pkg, "..", "..", "scripts", "npm-assemble.mjs");

type PackageJson = Readonly<Record<string, unknown>> & { readonly version: string };

const readPackage = (path: string): PackageJson => JSON.parse(readFileSync(path, "utf8")) as PackageJson;

it("the committed package.json must carry no optionalDependencies", () => {
  const committed = readPackage(join(pkg, "package.json"));
  expect(committed.version).toMatch(/^\d+\.\d+\.\d+$/);
  expect("optionalDependencies" in committed).toBe(false);
});

it("npm-assemble must write the main package.json with each platform package pinned to its version, and nothing else changed", () => {
  const dir = mkdtempSync(join(tmpdir(), "nmax-assemble-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  const out = join(dir, "package.json");

  const run = spawnSync(process.execPath, [script, out], { encoding: "utf8" });
  expect(run.status, run.stderr).toBe(0);

  const committed = readPackage(join(pkg, "package.json"));
  const { optionalDependencies, ...rest } = readPackage(out);
  expect(optionalDependencies).toStrictEqual({
    "@techycorp/nmax-darwin-arm64": committed.version,
    "@techycorp/nmax-linux-arm64-gnu": committed.version,
    "@techycorp/nmax-linux-x64-gnu": committed.version,
  });
  expect(rest).toStrictEqual(committed);
});
