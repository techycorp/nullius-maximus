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
  | { readonly kind: "path"; readonly text: string; readonly negated: boolean; readonly path: string };

export type Parsed = { readonly patterns: readonly Pattern[]; readonly problems: readonly string[] };

const SEGMENT = "[A-Za-z0-9_.-]+";
const PATH = new RegExp(`^${SEGMENT}(/${SEGMENT})*$`);
const EXTENSION = /^!\*\*\.([A-Za-z0-9]+)$/;
const DIRECTORY = new RegExp(`^(!?)(${SEGMENT}(?:/${SEGMENT})*)/\\*\\*$`);

const FORMS = "`**`, `!**.<ext>`, `[!]<dir>/**` or `[!]<path>`";

/** One entry as a pattern, or undefined when it isn't one of the forms. */
const patternOf = (text: string): Pattern | undefined => {
  if (text === "**") return { kind: "all", text };
  const extension = text.match(EXTENSION);
  if (extension) return { kind: "extension", text, suffix: `.${extension[1]}` };
  const directory = text.match(DIRECTORY);
  if (directory && !directory[2].split("/").some((s) => s === "." || s === "..")) {
    return { kind: "directory", text, negated: directory[1] === "!", prefix: `${directory[2]}/` };
  }
  const negated = text.startsWith("!");
  const path = negated ? text.slice(1) : text;
  if (PATH.test(path) && !path.split("/").some((s) => s === "." || s === "..")) {
    return { kind: "path", text, negated, path };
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
    default: {
      const exhaustive: never = pattern;
      return exhaustive;
    }
  }
};

const positive = (pattern: Pattern): boolean =>
  pattern.kind === "all" || ((pattern.kind === "path" || pattern.kind === "directory") && !pattern.negated);

/** Whether the filter keeps `path`: the last pattern matching it is positive. */
export const kept = (patterns: readonly Pattern[], path: string): boolean => {
  const last = patterns.findLast((p) => matches(p, path));
  return last !== undefined && positive(last);
};

/** Whether a change to `paths` runs the workflow: the filter keeps one of them. */
export const runs = (patterns: readonly Pattern[], paths: readonly string[]): boolean =>
  paths.some((path) => kept(patterns, path));
