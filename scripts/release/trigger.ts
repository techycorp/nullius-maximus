// Whether a pull request's changed paths run the release dry run, by
// release.yml's `on.pull_request.paths` (docs/decisions/0005).
//
// Only these forms are read, each a row of GitHub's "Patterns to match file
// paths" (docs.github.com, workflow syntax), so the matching can't drift from
// GitHub's:
//   `**`            "The `**` wildcard matches any character including slash (`/`).
//                   This is the default behavior when you don't use a `path`
//                   filter." So it matches dot paths (.github/...) too.
//   `!**.<ext>`     the `'**.js'` row: "Matches all `.js` files in the repository."
//   `<dir>/**`, `!<dir>/**`  the `docs/**` row: "Any files in the `docs`
//                   directory and its subdirectories at the root of the repository."
//   `!<path>`, `<path>`  a path, from the root: "Path patterns must match the
//                   whole path, and start from the repository's root."
//   `!<glob>`, `<glob>`  such a path whose segments may also hold the
//                   "Filter pattern cheat sheet"'s `[]`: "Matches one
//                   alphanumeric character listed in the brackets or included
//                   in ranges", its ranges within a-z, A-Z or 0-9 as the sheet
//                   says; and, after a segment's first character, `*`:
//                   "Matches zero or more characters, but does not match the
//                   `/` character". A segment starting with `*` is refused: the
//                   docs don't say whether it matches a name starting with `.`.
// and the order: "A matching negative pattern (prefixed with `!`) after a
// positive match will exclude the path. A matching positive pattern after a
// negative match will include the path again." So the last matching pattern
// decides, and a path no pattern matches doesn't run the workflow.
//
// The answer assumes a diff within GitHub's limits ("Git diff comparisons"):
// "If a push contains more than 1,000 commits, the workflow will always run."
// "If generating the diff times out, the workflow will always run." And past
// 3,000 changed files, a match outside the first 3,000 doesn't run it.

export type Pattern =
  | { readonly kind: "all"; readonly text: string }
  | { readonly kind: "extension"; readonly text: string; readonly suffix: string }
  | { readonly kind: "directory"; readonly text: string; readonly negated: boolean; readonly prefix: string }
  | { readonly kind: "path"; readonly text: string; readonly negated: boolean; readonly path: string }
  | { readonly kind: "glob"; readonly text: string; readonly negated: boolean; readonly regex: RegExp };

export type Parsed = { readonly patterns: readonly Pattern[]; readonly problems: readonly string[] };

const SEGMENT = "[A-Za-z0-9_.-]+";
const PATH = new RegExp(`^${SEGMENT}(/${SEGMENT})*$`);
const EXTENSION = /^!\*\*\.([A-Za-z0-9]+)$/;
const DIRECTORY = new RegExp(`^(!?)(${SEGMENT}(?:/${SEGMENT})*)/\\*\\*$`);
const LITERAL = "[A-Za-z0-9_.-]";
const CLASS = "\\[(?:[a-z]-[a-z]|[A-Z]-[A-Z]|[0-9]-[0-9]|[A-Za-z0-9])+\\]";
const GLOB_SEGMENT = `(?:${LITERAL}|${CLASS})(?:${LITERAL}|${CLASS}|\\*)*`;
const GLOB = new RegExp(`^${GLOB_SEGMENT}(?:/${GLOB_SEGMENT})*$`);
const CLASSES = /\[[^\]]*\]/g;

const FORMS = "`**`, `!**.<ext>`, `[!]<dir>/**`, `[!]<path>` or `[!]<glob>` (`[...]`, and `*` past a segment's start)";

const dotSegment = (path: string): boolean => path.split("/").some((s) => s === "." || s === "..");

/** Whether each range in the glob's classes runs upward, as a range must. */
const rangesUpward = (glob: string): boolean =>
  (glob.match(CLASSES) ?? []).every((c) => [...c.matchAll(/(.)-(.)/g)].every(([, from, to]) => from <= to));

/** The glob as a regex over a whole path: a class as written, `*` short of a slash. */
const globRegex = (glob: string): RegExp =>
  new RegExp(`^${glob.replace(/\[[^\]]*\]|\*|\./g, (t) => (t === "*" ? "[^/]*" : t === "." ? "\\." : t))}$`);

/** One entry as a pattern, or undefined when it isn't one of the forms. */
const patternOf = (text: string): Pattern | undefined => {
  if (text === "**") return { kind: "all", text };
  const extension = text.match(EXTENSION);
  if (extension) return { kind: "extension", text, suffix: `.${extension[1]}` };
  const directory = text.match(DIRECTORY);
  if (directory && !dotSegment(directory[2])) {
    return { kind: "directory", text, negated: directory[1] === "!", prefix: `${directory[2]}/` };
  }
  const negated = text.startsWith("!");
  const path = negated ? text.slice(1) : text;
  if (dotSegment(path)) return undefined;
  if (PATH.test(path)) return { kind: "path", text, negated, path };
  if (GLOB.test(path) && !path.includes("**") && rangesUpward(path)) {
    return { kind: "glob", text, negated, regex: globRegex(path) };
  }
  return undefined;
};

/** The patterns of a paths list, and a problem per entry outside the forms. */
export const parsePatterns = (list: unknown): Parsed => {
  if (!Array.isArray(list)) return { patterns: [], problems: ["the pull_request trigger needs a paths list"] };
  const entries = list.map((v) => ({
    text: typeof v === "string" ? v : JSON.stringify(v),
    pattern: typeof v === "string" ? patternOf(v) : undefined,
  }));
  return {
    patterns: entries.flatMap((e) => (e.pattern ? [e.pattern] : [])),
    problems: entries
      .filter((e) => e.pattern === undefined)
      .map((e) => `the paths pattern ${JSON.stringify(e.text)} isn't one of ${FORMS}`),
  };
};

const matches = (pattern: Pattern, path: string): boolean => {
  switch (pattern.kind) {
    case "all":
      return true;
    case "extension":
      return path.endsWith(pattern.suffix);
    case "directory":
      return path.startsWith(pattern.prefix);
    case "path":
      return path === pattern.path;
    case "glob":
      return pattern.regex.test(path);
    default: {
      const exhaustive: never = pattern;
      return exhaustive;
    }
  }
};

const positive = (pattern: Pattern): boolean =>
  pattern.kind === "all" ||
  ((pattern.kind === "path" || pattern.kind === "directory" || pattern.kind === "glob") && !pattern.negated);

/** Whether the filter keeps `path`: the last pattern matching it is positive. */
export const kept = (patterns: readonly Pattern[], path: string): boolean => {
  const last = patterns.findLast((p) => matches(p, path));
  return last !== undefined && positive(last);
};

/** Whether a change to `paths` runs the workflow: the filter keeps one of them. */
export const runs = (patterns: readonly Pattern[], paths: readonly string[]): boolean =>
  paths.some((path) => kept(patterns, path));
