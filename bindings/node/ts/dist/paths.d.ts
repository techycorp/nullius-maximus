/** A frame's file as a path: `file://`, a `?…` query and a `#…` fragment stripped. */
export declare const strippedPath: (name: string) => string;
/** Whether `path` is one of nmax's own files (a path that doesn't resolve isn't). */
export declare const isNmax: (path: string) => boolean;
/** Whether `path` is nmax's run handle (handle.ts or handle.js), whose frames a backtrace skips. */
export declare const isHandle: (path: string) => boolean;
