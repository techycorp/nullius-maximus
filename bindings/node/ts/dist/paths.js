// Files as stack frames name them, and whether a file is nmax's own. No
// vitest import: the runner entry uses these too.
import { realpathSync } from "node:fs";
import { basename, dirname, sep } from "node:path";
import { fileURLToPath } from "node:url";
/** nmax's own directory (ts/src or ts/dist): frames in it are nmax's. */
const NMAX_DIR = realpathSync(dirname(fileURLToPath(import.meta.url)));
/** A frame's file as a path: `file://`, a `?…` query and a `#…` fragment stripped. */
export const strippedPath = (name) => {
    const bare = name.replace(/[?#].*$/, "");
    return bare.startsWith("file://") ? fileURLToPath(bare) : bare;
};
const nmaxFiles = new Map();
/** Whether `path` is one of nmax's own files (a path that doesn't resolve isn't). */
export const isNmax = (path) => {
    const known = nmaxFiles.get(path);
    if (known !== undefined)
        return known;
    let own;
    try {
        own = realpathSync(path).startsWith(NMAX_DIR + sep);
    }
    catch {
        own = false;
    }
    nmaxFiles.set(path, own);
    return own;
};
/** Whether `path` is nmax's run handle (handle.ts or handle.js), whose frames a backtrace skips. */
export const isHandle = (path) => isNmax(path) && /^handle\.[jt]s$/.test(basename(path));
