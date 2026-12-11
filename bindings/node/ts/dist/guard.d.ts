/** Runs the guarded real tier in `cwd` with the bin's arguments, prints its verdict, and returns the exit code. */
export declare const guard: (argv: readonly string[], cwd: string) => Promise<number>;
