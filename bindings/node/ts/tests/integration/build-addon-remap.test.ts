// scripts/build-addon.mjs keeps the build machine's paths out of the addon
// (P2's plan, 2.6): it passes scripts/remap-rustflags' flags through
// RUSTFLAGS, after any inherited flags so they win, builds into
// <root>/target/remapped (apart from the gate's unflagged cargo runs) and
// copies the library from there; librarySource also gives the path part 7's
// cross build will use, <root>/target/remapped/<triple>/release. It refuses
// CARGO_ENCODED_RUSTFLAGS, which cargo reads in place of RUSTFLAGS, and
// CARGO_BUILD_RUSTFLAGS and CARGO_TARGET_<tuple>_RUSTFLAGS, which RUSTFLAGS
// silently overrides. The addon the gate built for this platform, ts/native's,
// passes scripts/path-check --expect-remapped.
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
type NapiCross =
  | { readonly ok: true; readonly triple: string; readonly command: string; readonly args: readonly string[] }
  | { readonly ok: false; readonly message: string };
type AddonBuild = {
  readonly librarySource: (root: string, library: string, triple?: string) => string;
  readonly remappedEnv: (vars: Vars, flags: string) => Remapped;
  readonly napiCross: (root: string, key: string, out: string) => NapiCross;
};

// scripts/ is outside the tsconfig and holds plain .mjs, as build-addon.mjs
// runs before tsc in the gate; a typed dynamic import keeps tsc out of it.
const addonBuild = async (): Promise<AddonBuild> =>
  (await import(pathToFileURL(join(root, "scripts", "addon-build.mjs")).href)) as AddonBuild;

const FLAGS = "--remap-path-prefix=/r=/nmax --remap-path-prefix=/c=/cargo";
const ENCODED_REFUSAL =
  "CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of RUSTFLAGS, dropping the path remap; unset it";
const overridden = (name: string): string =>
  `${name} is set, and the RUSTFLAGS this build sets would make cargo ignore it; unset it, or move its flags into RUSTFLAGS`;

const hereKey = (): string => {
  const picked = targetFor(hereNow());
  if (!picked.ok) throw new Error(picked.message);
  return picked.value.key;
};

/** build-addon --target <this platform's key>, which leaves ts/native as it was, with `vars` added. */
const buildAddon = (vars: Readonly<Record<string, string>>) =>
  spawnSync(process.execPath, [join(root, "scripts", "build-addon.mjs"), "--target", hereKey()], {
    cwd: root,
    encoding: "utf8",
    timeout: 600_000,
    env: { ...process.env, ...vars },
  });

describe("librarySource", () => {
  it("must be <root>/target/remapped/release/<library> for a host build", async () => {
    const { librarySource } = await addonBuild();
    expect(librarySource("/r", "libnmax_node.so")).toBe("/r/target/remapped/release/libnmax_node.so");
  });

  it("must be <root>/target/remapped/<triple>/release/<library>, the path part 7's cross build will use", async () => {
    const { librarySource } = await addonBuild();
    expect(librarySource("/r", "libnmax_node.so", "aarch64-unknown-linux-gnu")).toBe(
      "/r/target/remapped/aarch64-unknown-linux-gnu/release/libnmax_node.so",
    );
  });
});

// The release's Linux addons need glibc 2.17 at most (P2's plan, 1a): built
// through napi's own cross toolchain, whose sysroot is glibc 2.17, into
// target/remapped/<triple>/release.
describe("napiCross", () => {
  it.each([
    { key: "linux-x64-gnu", triple: "x86_64-unknown-linux-gnu" },
    { key: "linux-arm64-gnu", triple: "aarch64-unknown-linux-gnu" },
  ])("must build $key for $triple with --use-napi-cross into target/remapped, locked", async ({ key, triple }) => {
    const { napiCross } = await addonBuild();
    expect(napiCross("/r", key, "/o")).toStrictEqual({
      ok: true,
      triple,
      command: "/r/bindings/node/node_modules/.bin/napi",
      args: [
        "build",
        "--release",
        "--use-napi-cross",
        "--target",
        triple,
        "--target-dir",
        "/r/target/remapped",
        "--manifest-path",
        "/r/bindings/node/Cargo.toml",
        "--package-json-path",
        "/r/bindings/node/package.json",
        "--output-dir",
        "/o",
        "--binary-only",
        "--",
        "--locked",
      ],
    });
  });

  it("must refuse a key that isn't Linux glibc", async () => {
    const { napiCross } = await addonBuild();
    expect(napiCross("/r", "darwin-arm64", "/o")).toStrictEqual({
      ok: false,
      message: "--napi-cross builds the Linux glibc keys only, not darwin-arm64",
    });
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
    expect(remappedEnv({ CARGO_ENCODED_RUSTFLAGS: "" }, FLAGS)).toStrictEqual({ ok: false, message: ENCODED_REFUSAL });
  });

  it.each([{ name: "CARGO_BUILD_RUSTFLAGS" }, { name: "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS" }])(
    "must refuse $name, which RUSTFLAGS overrides",
    async ({ name }) => {
      const { remappedEnv } = await addonBuild();
      expect(remappedEnv({ [name]: "-C target-cpu=native" }, FLAGS)).toStrictEqual({ ok: false, message: overridden(name) });
    },
  );

  it("must pass a CARGO_TARGET_ variable that isn't rustflags", async () => {
    const { remappedEnv } = await addonBuild();
    expect(remappedEnv({ CARGO_TARGET_DIR: "/t" }, FLAGS)).toStrictEqual({ ok: true, vars: { CARGO_TARGET_DIR: "/t", RUSTFLAGS: FLAGS } });
  });
});

it(
  "build-addon must refuse to build with CARGO_ENCODED_RUSTFLAGS set",
  () => {
    const out = buildAddon({ CARGO_ENCODED_RUSTFLAGS: "--cfg=nmax_probe" });
    expect(out.stderr).toBe(`build-addon: ${ENCODED_REFUSAL}\n`);
    expect(out.status).toBe(1);
  },
  600_000,
);

it("build-addon must refuse --napi-cross without --target", () => {
  const out = spawnSync(process.execPath, [join(root, "scripts", "build-addon.mjs"), "--napi-cross"], {
    cwd: root,
    encoding: "utf8",
    timeout: 60_000,
  });
  expect(out.stderr).toBe("build-addon: --napi-cross needs --target <key>\n");
  expect(out.status).toBe(1);
});

it(
  "build-addon must name remap-rustflags' failure and stop",
  () => {
    const out = buildAddon({ CARGO_HOME: "/x/my cargo" });
    expect(out.stderr).toBe(
      "remap-rustflags: /x/my cargo holds whitespace, which RUSTFLAGS splits on; build from a path without it\n" +
        "build-addon: scripts/remap-rustflags failed, so the addon can't be built without build-machine paths\n",
    );
    expect(out.status).toBe(1);
  },
  600_000,
);

it("ts/native's addon for this platform must hold remapped paths and no build-machine path", () => {
  const picked = targetFor(hereNow());
  if (!picked.ok) throw new Error(picked.message);
  const addon = join(pkg, "ts", "native", picked.value.addon);
  expect(existsSync(addon), `${addon}: the gate builds it first (scripts/build-addon.mjs)`).toBe(true);
  const out = spawnSync(join(root, "scripts", "path-check"), ["--root", root, "--expect-remapped", addon], {
    encoding: "utf8",
    timeout: 60_000,
  });
  expect(out.stderr).toBe("");
  expect(out.stdout).toBe("path-check: ok (1 file)\n");
  expect(out.status).toBe(0);
});
