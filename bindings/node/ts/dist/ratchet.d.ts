/** Runs the ratchet in `cwd` with the bin's arguments, prints its verdict, and returns the exit code. */
export declare const ratchet: (argv: readonly string[], cwd: string) => Promise<number>;
