// The tracked files the release reaches (workflow-check's rule 19), from the
// workflow's own text (its parsed values, so not its comments) and from every
// build tool's entry point the filter keeps (ENTRY_POINTS: the gem's
// extconf.rb runs through rake, not through the workflow's text), then from
// each file reached, read whole, comments included, so the reach errs wide.
// A file's references, each resolved to tracked files:
//   - `scripts/<path>` anywhere: every tracked file that is it or ends in
//     `/scripts/<path>` (build-gem.rb runs `scripts/compile.rb` from its own
//     dir);
//   - a relative path, `./x` or `../x`, from the file's dir, as it is or with
//     .rb, .ts, .mjs or .js added (imports, `File.expand_path`, `#[path]`);
//   - `$here/x`, `${here}/x`, `$(dirname "$0")/x`: x beside the file;
//   - `require_relative "x"`, `#[path = "x"]`, `include_str!("x")` and the
//     like: x from the file's dir.
// Not seen (its blind spots): a path joined from segments
// (`join(root, "scripts", "remap-rustflags")`), one built from variables or
// read from a file, a glob (`Dir["lib/**"]`), a build tool's own hops that
// don't name the file (a rake task loading by pattern, cargo finding
// `build.rs` itself), and a package's Cargo.toml, package.json or
// pyproject.toml naming a file relative to its own dir without `./`
// (`readme = "README.md"`).

import { posix } from "node:path";

/** The files every build tool starts from, wherever they are. */
export const ENTRY_POINTS: readonly RegExp[] = [
  /(^|\/)Rakefile$/,
  /(^|\/)extconf\.rb$/,
  /(^|\/)build\.rs$/,
  /(^|\/)Cargo\.toml$/,
  /(^|\/)package\.json$/,
  /(^|\/)pyproject\.toml$/,
  /\.gemspec$/,
  /(^|\/)Gemfile$/,
];

/** A file's text, or undefined when it can't be read or isn't text. */
export type Reader = (path: string) => string | undefined;

const SCRIPT_TOKEN = /(?:[\w.-]+\/)*scripts\/[\w.-]+(?:\/[\w.-]+)*/g;
const RELATIVE = /(?<![\w.\/-])(\.\.?\/[\w.\/-]*[\w-])/g;
const BESIDE = /\$(?:\{here\}|here|\(dirname "\$0"\))\/([\w.\/-]*[\w-])/g;
const FROM_DIR = /(?:require_relative\s*\(?\s*|#\[path\s*=\s*|include(?:_str|_bytes)?!\(\s*)["']([^"']+)["']/g;
const EXTENSIONS = ["", ".rb", ".ts", ".mjs", ".js"];

/** `path` from `dir`, normalised, or undefined when it leaves the repo. */
const resolved = (dir: string, path: string): string | undefined => {
  const joined = posix.normalize(posix.join(dir, path));
  return joined.startsWith("../") || joined === ".." || posix.isAbsolute(joined) ? undefined : joined;
};

const existing = (files: ReadonlySet<string>, path: string | undefined): string[] =>
  path === undefined ? [] : EXTENSIONS.map((e) => path + e).filter((p) => files.has(p));

const scriptTokens = (text: string, files: readonly string[]): string[] =>
  [...text.matchAll(SCRIPT_TOKEN)]
    .map((m) => m[0].replace(/^(?:\.\.?\/)+/, ""))
    .flatMap((t) => files.filter((f) => f === t || f.endsWith(`/${t}`)));

/** The tracked files `text`, the text of a file in `dir`, refers to. */
export const references = (text: string, dir: string, files: readonly string[], tracked: ReadonlySet<string>): string[] => [
  ...scriptTokens(text, files),
  ...[...text.matchAll(RELATIVE)].flatMap((m) => existing(tracked, resolved(dir, m[1]))),
  ...[...text.matchAll(BESIDE)].flatMap((m) => existing(tracked, resolved(dir, m[1]))),
  ...[...text.matchAll(FROM_DIR)].flatMap((m) => existing(tracked, resolved(dir, m[1]))),
];

/** Every tracked file reached from `start` (the workflow's text, read from
 * the root) and from the entry points among `starts`, following references. */
export const reach = (start: string, starts: readonly string[], files: readonly string[], read: Reader): ReadonlySet<string> => {
  const tracked = new Set(files);
  const seen = new Set<string>();
  const todo = [...references(start, ".", files, tracked), ...starts.filter((f) => ENTRY_POINTS.some((e) => e.test(f)))];
  while (todo.length > 0) {
    const file = todo.pop() as string;
    if (seen.has(file)) continue;
    seen.add(file);
    const text = read(file);
    if (text !== undefined) todo.push(...references(text, posix.dirname(file), files, tracked).filter((f) => !seen.has(f)));
  }
  return seen;
};

/** The paths `text` names whole: each run of word characters, dots, dashes
 * and slashes, as it is and without a trailing dot (a sentence's end). */
export const namedPaths = (text: string): ReadonlySet<string> =>
  new Set([...text.matchAll(/[\w.\/-]+/g)].flatMap((m) => [m[0], m[0].replace(/\.+$/, "")]));
