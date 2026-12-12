// scripts/build-addon.mjs's two modes (P2's plan, 2.3). With no flag (the
// gate's) it writes ts/native, which the loader uses first; `--target <key>`
// (the release workflow's node-build) writes the platform package's files,
// npm/<key>/nmax.<key>.node and npm/<key>/build.json, and leaves ts/native as
// it was. A key other than this platform's is refused: each platform's addon
// is built on that platform.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, rmSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, it } from "vitest";

import { hereNow, targetFor } from "../../src/platform.js";

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const root = join(pkg, "..", "..");
const script = join(root, "scripts", "build-addon.mjs");

const hereKey = (): string => {
  const picked = targetFor(hereNow());
  if (!picked.ok) throw new Error(picked.message);
  return picked.value.key;
};

const readJson = (path: string): Record<string, unknown> => JSON.parse(readFileSync(path, "utf8")) as Record<string, unknown>;

const buildAddon = (...args: readonly string[]) =>
  spawnSync(process.execPath, [script, ...args], { cwd: root, encoding: "utf8", timeout: 600_000 });

it("build-addon --target must refuse a key other than this platform's, naming both", () => {
  const out = buildAddon("--target", "linux-riscv64-gnu");
  expect(out.stderr).toBe(
    `build-addon: --target linux-riscv64-gnu isn't this platform's key, ${hereKey()}; build each platform's addon on it\n`,
  );
  expect(out.status).toBe(1);
});

it("build-addon must refuse an argument it doesn't know, rather than build into ts/native", () => {
  const out = buildAddon("--target=darwin-arm64");
  expect(out.stderr).toBe("build-addon: unknown argument --target=darwin-arm64; usage: build-addon.mjs [--target <key> [--napi-cross]]\n");
  expect(out.status).toBe(1);
});

/** Whether the addon at `path`, loaded in a child Node, exports sourceRealLocal (the local-network feature's). */
const hasLocalNetwork = (path: string): string => {
  const out = spawnSync(
    process.execPath,
    ["-e", "process.stdout.write(typeof require(process.argv[1]).sourceRealLocal)", path],
    { encoding: "utf8", timeout: 60_000 },
  );
  expect(out.status, out.stderr).toBe(0);
  return out.stdout;
};

it(
  "build-addon --target must write npm/<key>'s addon and build.json and leave ts/native as it was",
  () => {
    const key = hereKey();
    const out = join(pkg, "npm", key);
    rmSync(join(out, `nmax.${key}.node`), { force: true });
    rmSync(join(out, "build.json"), { force: true });
    const nativeFiles = [join(pkg, "ts", "native", "build.json"), join(pkg, "ts", "native", `nmax.${key}.node`)];
    const modified = (): readonly number[] => nativeFiles.map((path) => statSync(path).mtimeMs);
    const nativeBefore = modified();

    const run = buildAddon("--target", key);
    expect(run.status, run.stderr).toBe(0);
    expect(existsSync(join(out, "build.json"))).toBe(true);

    const build = readJson(join(out, "build.json"));
    expect(build.version).toBe(readJson(join(pkg, "package.json")).version);
    expect(build.platform).toBe(`${process.platform}-${process.arch}`);
    expect(String(build.commit)).toMatch(/^[0-9a-f]{40}(-dirty)?$/);
    expect(hasLocalNetwork(join(pkg, "ts", "native", `nmax-test.${key}.node`))).toBe("function");
    expect(hasLocalNetwork(join(out, `nmax.${key}.node`))).toBe("undefined");
    expect(modified()).toStrictEqual(nativeBefore);
  },
  600_000,
);
