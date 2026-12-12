// The path remap for scripts/build-addon.mjs (P2's plan, 2.6): where the
// remapped build's library lands, and the build's environment.
import { join } from "node:path";

const ENCODED_REFUSAL =
  "CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of RUSTFLAGS, dropping the path remap; unset it";
const OVERRIDDEN = /^CARGO_BUILD_RUSTFLAGS$|^CARGO_TARGET_.+_RUSTFLAGS$/;

/** The target dir of the remapped build: apart from the gate's unflagged cargo runs, so neither rebuilds the other. */
export const remappedTargetDir = (root) => join(root, "target", "remapped");

/**
 * The built library: <target dir>/release/<library>, or, the path part 7's
 * cross build will use, <target dir>/<triple>/release/<library>.
 */
export const librarySource = (root, library, triple) =>
  join(remappedTargetDir(root), ...(triple === undefined ? [] : [triple]), "release", library);

/**
 * `vars` with `flags` at the end of RUSTFLAGS, after any inherited flags, so
 * the remap wins. Cargo takes one source of rustflags, the first set of:
 * CARGO_ENCODED_RUSTFLAGS, RUSTFLAGS, target.<tuple>.rustflags (env
 * CARGO_TARGET_<tuple>_RUSTFLAGS), build.rustflags (env
 * CARGO_BUILD_RUSTFLAGS). So CARGO_ENCODED_RUSTFLAGS would drop the remap,
 * and the RUSTFLAGS set here would silently drop the other two: all three
 * are refused. Rustflags in a cargo config file are dropped the same way and
 * aren't detected here; nothing in the repo sets them (part 7's release
 * checks the built artifacts with scripts/path-check).
 *
 * Source claim, cargo's config reference
 * (https://github.com/rust-lang/cargo/blob/a9febdf6cc89ba9df076419982f51cc4debf396b/doc/book/src/reference/config.md):
 * lines 612-617, "order, with the first one being used: 1. `CARGO_ENCODED_RUSTFLAGS`
 * environment variable. 2. `RUSTFLAGS` environment variable. 3. All matching
 * `target.<tuple>.rustflags` and `target.<cfg>.rustflags`"; line 618, "4. `build.rustflags`
 * config value."; line 606, "* Environment: `CARGO_BUILD_RUSTFLAGS` or
 * `CARGO_ENCODED_RUSTFLAGS` or `RUSTFLAGS`"; line 1517, "* Environment:
 * `CARGO_TARGET_<tuple>_RUSTFLAGS`".
 */
export const remappedEnv = (vars, flags) => {
  if (vars.CARGO_ENCODED_RUSTFLAGS !== undefined) return { ok: false, message: ENCODED_REFUSAL };
  const overridden = Object.keys(vars).find((name) => OVERRIDDEN.test(name) && vars[name] !== undefined);
  if (overridden !== undefined) {
    return {
      ok: false,
      message: `${overridden} is set, and the RUSTFLAGS this build sets would make cargo ignore it; unset it, or move its flags into RUSTFLAGS`,
    };
  }
  const inherited = vars.RUSTFLAGS ?? "";
  return { ok: true, vars: { ...vars, RUSTFLAGS: inherited === "" ? flags : `${inherited} ${flags}` } };
};
