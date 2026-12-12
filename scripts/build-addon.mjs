#!/usr/bin/env node
// Builds the native addon (the archive's ts-wrapper plan, writer's call 15;
// P2's plan, 2.3). With no flag, the gate's: a release build
// of bindings/node's crate with the package's version and the source commit
// compiled in, copied to ts/native/nmax.<key>.node, and ts/native/build.json
// recording the same version and commit and the platform built for. Then the test addon,
// ts/native/nmax-test.<key>.node: the same build with the
// `local-network` feature (`sourceRealLocal`, for nmax's own tests against a
// local server). Never shipped: package.json's `files` doesn't list it, and
// .gitignore keeps it out of the repo. The platform's files come from
// ts/src/platform.ts's `targetFor`, through the committed ts/dist (this runs
// before tsc in the gate; ts-fresh-check keeps ts/dist current).
//
// Every build passes scripts/remap-rustflags' flags at the end of RUSTFLAGS
// and builds into <root>/target/remapped, so the addon holds no build-machine
// path (P2's plan, 2.6; scripts/addon-build.mjs). CARGO_ENCODED_RUSTFLAGS is
// refused, as cargo would read it in place of RUSTFLAGS; so are
// CARGO_BUILD_RUSTFLAGS and CARGO_TARGET_<tuple>_RUSTFLAGS, which RUSTFLAGS
// would silently override.
//
// `--target <key>`, the release's: the shipped addon and its build.json only,
// into the platform package's directory, bindings/node/npm/<key>, leaving
// ts/native as it was. <key> must be this platform's: cargo builds for the
// host, so each platform's addon is built on that platform.
//
// `--napi-cross`, with `--target <key>` for a Linux glibc key: the shipped
// addon is built through napi's cross toolchain, glibc 2.17
// (scripts/addon-build.mjs' napiCross), and copied from
// target/remapped/<triple>/release.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { hereNow, targetFor } from "../bindings/node/ts/dist/platform.js";
import { librarySource, napiCross, remappedEnv, remappedTargetDir } from "./addon-build.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const pkg = join(root, "bindings", "node");

const args = process.argv.slice(2);
const flag = args.indexOf("--target");
const wanted = flag === -1 ? undefined : args[flag + 1];
const cross = args.includes("--napi-cross");
const unknown = args.filter((arg, i) => !(i === flag || (flag !== -1 && i === flag + 1) || arg === "--napi-cross"));
if (unknown.length > 0) {
  console.error(`build-addon: unknown argument ${unknown[0]}; usage: build-addon.mjs [--target <key> [--napi-cross]]`);
  process.exit(1);
}
if (cross && flag === -1) {
  console.error("build-addon: --napi-cross needs --target <key>");
  process.exit(1);
}

const picked = targetFor(hereNow());
if (!picked.ok) {
  console.error(`build-addon: ${picked.message}`);
  process.exit(1);
}
const target = picked.value;
if (flag !== -1 && wanted !== target.key) {
  console.error(`build-addon: --target ${wanted ?? "(no key)"} isn't this platform's key, ${target.key}; build each platform's addon on it`);
  process.exit(1);
}

/** scripts/remap-rustflags' flags; its own refusal reaches stderr, then build-addon stops. */
const remapFlags = () => {
  try {
    return execFileSync(join(root, "scripts", "remap-rustflags"), ["--rustflags"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "inherit"],
    }).trim();
  } catch {
    console.error("build-addon: scripts/remap-rustflags failed, so the addon can't be built without build-machine paths");
    process.exit(1);
  }
};

const remapped = remappedEnv(process.env, remapFlags());
if (!remapped.ok) {
  console.error(`build-addon: ${remapped.message}`);
  process.exit(1);
}

const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();
const version = JSON.parse(readFileSync(join(pkg, "package.json"), "utf8")).version;
const dirty = git("status", "--porcelain") !== "";
const commit = git("rev-parse", "HEAD") + (dirty ? "-dirty" : "");

const out = wanted === undefined ? join(pkg, "ts", "native") : join(pkg, "npm", target.key);
const shown = wanted === undefined ? "ts/native" : `npm/${target.key}`;
mkdirSync(out, { recursive: true });

/** Builds nmax-node (bindings/node) with `features` and copies the library to `out`/`name`. */
const build = (features, name) => {
  const cargoArgs = ["build", "--release", "--locked", "-p", "nmax-node", "--target-dir", remappedTargetDir(root), ...features];
  execFileSync("cargo", cargoArgs, {
    cwd: root,
    stdio: "inherit",
    env: { ...remapped.vars, NMAX_PACKAGE_VERSION: version, NMAX_COMMIT: commit },
  });
  copyFileSync(librarySource(root, target.library), join(out, name));
  console.error(`build-addon: ${shown}/${name} ${version} ${commit}`);
};

/** The shipped addon through napi's cross toolchain, copied to `out`/`name`. */
const buildCross = (name) => {
  const scratch = mkdtempSync(join(tmpdir(), "nmax-napi-"));
  const plan = napiCross(root, target.key, scratch);
  if (!plan.ok) {
    rmSync(scratch, { recursive: true, force: true });
    console.error(`build-addon: ${plan.message}`);
    process.exit(1);
  }
  execFileSync(plan.command, plan.args, {
    cwd: pkg,
    stdio: "inherit",
    env: { ...remapped.vars, NMAX_PACKAGE_VERSION: version, NMAX_COMMIT: commit },
  });
  rmSync(scratch, { recursive: true, force: true });
  copyFileSync(librarySource(root, target.library, plan.triple), join(out, name));
  console.error(`build-addon: ${shown}/${name} ${version} ${commit} (${plan.triple}, napi cross)`);
};

// No test addon outlives a build that fails before replacing it.
if (wanted === undefined) rmSync(join(out, target.testAddon), { force: true });
if (cross) buildCross(target.addon);
else build([], target.addon);
writeFileSync(join(out, "build.json"), `${JSON.stringify({ version, commit, platform: target.record }, null, 2)}\n`);
if (wanted === undefined) build(["--features", "local-network"], target.testAddon);
