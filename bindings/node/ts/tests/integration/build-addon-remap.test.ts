// scripts/build-addon.mjs keeps the build machine's paths out of the addon
// (P2's plan, 2.6): it passes scripts/remap-rustflags' flags through
// RUSTFLAGS, after any inherited flags so they win, builds into
// <root>/target/remapped (apart from the gate's unflagged cargo runs) and
// copies the library from there, or from <root>/target/remapped/<triple>/release
// for a cross build. It refuses CARGO_ENCODED_RUSTFLAGS, which cargo reads in
// place of RUSTFLAGS. The addon the gate built for this platform, ts/native's,
// passes scripts/path-check.
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { describe, expect, it } from "vitest";

import { hereNow, targetFor } from "../../src/platform.js";

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const root = join(pkg, "..", "..");

type Vars = Readonly<Record<string, string | undefined>>;
type Remapped = { readonly ok: true; readonly vars: Vars } | { readonly ok: false; readonly message: string };
type AddonBuild = {
  readonly librarySource: (root: string, library: string, triple?: string) => string;
  readonly remappedEnv: (vars: Vars, flags: string) => Remapped;
};

// scripts/ is outside the tsconfig and holds plain .mjs, as build-addon.mjs
// runs before tsc in the gate; a typed dynamic import keeps tsc out of it.
const addonBuild = async (): Promise<AddonBuild> =>
  (await import(pathToFileURL(join(root, "scripts", "addon-build.mjs")).href)) as AddonBuild;

const FLAGS = "--remap-path-prefix=/r=/nmax --remap-path-prefix=/c=/cargo";
const REFUSAL =
  "CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of RUSTFLAGS, dropping the path remap; unset it";

describe("librarySource", () => {
  it("must be <root>/target/remapped/release/<library> for a host build", async () => {
    const { librarySource } = await addonBuild();
    expect(librarySource("/r", "libnmax_node.so")).toBe("/r/target/remapped/release/libnmax_node.so");
  });

  it("must be <root>/target/remapped/<triple>/release/<library> for a cross build", async () => {
    const { librarySource } = await addonBuild();
    expect(librarySource("/r", "libnmax_node.so", "aarch64-unknown-linux-gnu")).toBe(
      "/r/target/remapped/aarch64-unknown-linux-gnu/release/libnmax_node.so",
    );
  });
});

describe("remappedEnv", () => {
  it.each([
    { name: "none inherited", vars: { PATH: "/bin" }, want: { PATH: "/bin", RUSTFLAGS: FLAGS } },
    { name: "inherited first, so the remap wins", vars: { RUSTFLAGS: "-C opt-level=3" }, want: { RUSTFLAGS: `-C opt-level=3 ${FLAGS}` } },
  ])("must end RUSTFLAGS with the remap flags: $name", async ({ vars, want }) => {
    const { remappedEnv } = await addonBuild();
    expect(remappedEnv(vars, FLAGS)).toStrictEqual({ ok: true, vars: want });
  });

  it("must refuse CARGO_ENCODED_RUSTFLAGS, set even to empty", async () => {
    const { remappedEnv } = await addonBuild();
    expect(remappedEnv({ CARGO_ENCODED_RUSTFLAGS: "" }, FLAGS)).toStrictEqual({ ok: false, message: REFUSAL });
  });
});

it(
  "build-addon must refuse to build with CARGO_ENCODED_RUSTFLAGS set",
  () => {
    const out = spawnSync(process.execPath, [join(root, "scripts", "build-addon.mjs")], {
      cwd: root,
      encoding: "utf8",
      timeout: 600_000,
      env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: "--cfg=nmax_probe" },
    });
    expect(out.stderr).toBe(`build-addon: ${REFUSAL}\n`);
    expect(out.status).toBe(1);
  },
  600_000,
);

it("ts/native's addon for this platform must hold no build-machine path", () => {
  const picked = targetFor(hereNow());
  if (!picked.ok) throw new Error(picked.message);
  const addon = join(pkg, "ts", "native", picked.value.addon);
  expect(existsSync(addon), `${addon}: the gate builds it first (scripts/build-addon.mjs)`).toBe(true);
  const out = spawnSync(join(root, "scripts", "path-check"), ["--root", root, addon], { encoding: "utf8", timeout: 60_000 });
  expect(out.stderr).toBe("");
  expect(out.stdout).toBe("path-check: ok (1 file)\n");
  expect(out.status).toBe(0);
});
