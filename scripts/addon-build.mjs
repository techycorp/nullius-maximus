// The path remap for scripts/build-addon.mjs (P2's plan, 2.6): where the
// remapped build's library lands, and the build's environment.
import { join } from "node:path";

const ENCODED_REFUSAL =
  "CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of RUSTFLAGS, dropping the path remap; unset it";

/** The target dir of the remapped build: apart from the gate's unflagged cargo runs, so neither rebuilds the other. */
export const remappedTargetDir = (root) => join(root, "target", "remapped");

/** The built library: <target dir>/release/<library>, or <target dir>/<triple>/release/<library> for a cross build. */
export const librarySource = (root, library, triple) =>
  join(remappedTargetDir(root), ...(triple === undefined ? [] : [triple]), "release", library);

/**
 * `vars` with `flags` at the end of RUSTFLAGS, after any inherited flags, so
 * the remap wins. Refuses CARGO_ENCODED_RUSTFLAGS, which cargo reads in place
 * of RUSTFLAGS. Source claim, cargo's config reference, "build.rustflags"
 * (https://github.com/rust-lang/cargo/blob/a9febdf6cc89ba9df076419982f51cc4debf396b/doc/book/src/reference/config.md,
 * lines 612-615): "order, with the first one being used: 1. `CARGO_ENCODED_RUSTFLAGS`
 * environment variable. 2. `RUSTFLAGS` environment variable."
 */
export const remappedEnv = (vars, flags) => {
  if (vars.CARGO_ENCODED_RUSTFLAGS !== undefined) return { ok: false, message: ENCODED_REFUSAL };
  const inherited = vars.RUSTFLAGS ?? "";
  return { ok: true, vars: { ...vars, RUSTFLAGS: inherited === "" ? flags : `${inherited} ${flags}` } };
};
