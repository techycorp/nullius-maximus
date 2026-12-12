// What the release's registry scripts share (P2's plan, 2.8): each
// registry's base URL and the URL of one artifact on it, the request (one
// GET with the release's User-Agent, no redirect followed), and how an answer
// reads as published or missing. What the registries answer is claimed in
// crates/nmax/tests/registries.rs.
//
// The base URLs are the defaults below. NMAX_RELEASE_TEST_BASE replaces
// every registry's origin, for tests against a local stub, and is honoured
// only when GITHUB_ACTIONS is unset: with GITHUB_ACTIONS set, to anything,
// empty included, the override is refused, so a stray variable can't
// redirect the release workflow.

export const USER_AGENT = "nmax-release (+https://github.com/techycorp/nullius-maximus)";
export const OVERRIDE = "NMAX_RELEASE_TEST_BASE";

export const DEFAULT_BASES = {
  crates: "https://crates.io",
  npm: "https://registry.npmjs.org",
  pypi: "https://pypi.org",
  rubygems: "https://rubygems.org",
} as const;

export type Registry = keyof typeof DEFAULT_BASES;

/** One artifact on a registry: a crate or npm package version, a PyPI file
 * (`key` the file name), or a gem version for one platform (`key` the exact
 * RubyGems platform string, `ruby` for the platform-independent gem). */
export type Artifact = {
  readonly registry: Registry;
  readonly name: string;
  readonly version: string;
  readonly key?: string;
};

export type Status = "published" | "missing";

/** A value, or the reason there is none. */
export type Outcome<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: string };

export const ok = <T>(value: T): Outcome<T> => ({ ok: true, value });
export const fail = <T>(error: string): Outcome<T> => ({ ok: false, error });

export type Environment = Readonly<Record<string, string | undefined>>;

const NEEDS: Readonly<Partial<Record<Registry, string>>> = { pypi: "a file", rubygems: "a platform" };

const isRegistry = (name: string): name is Registry => Object.hasOwn(DEFAULT_BASES, name);

/** `args` (registry, name, version, then the platform or file where the
 * registry needs one) as an artifact. */
export const artifact = (args: readonly string[]): Outcome<Artifact> => {
  const [registry, name, version, key, ...rest] = args;
  if (!registry || !name || !version) return fail("usage: <registry> <name> <version> [platform|file]");
  if (!isRegistry(registry)) return fail(`unknown registry ${registry}`);
  const needs = NEEDS[registry];
  if (needs && !key) return fail(`${registry} needs ${needs}`);
  if ((!needs && key) || rest.length > 0) return fail(`${registry} takes nothing after the version`);
  return ok({ registry, name, version, key });
};

/** The base URL for `registry`: the override outside GitHub Actions, else the
 * default. */
export const base = (registry: Registry, environment: Environment): Outcome<string> => {
  if (!Object.hasOwn(environment, OVERRIDE)) return ok(DEFAULT_BASES[registry]);
  if (Object.hasOwn(environment, "GITHUB_ACTIONS")) {
    return fail(`${OVERRIDE} is honoured only outside GitHub Actions, and GITHUB_ACTIONS is set`);
  }
  return ok((environment[OVERRIDE] ?? "").replace(/\/+$/, ""));
};

const path = (a: Artifact): string => {
  switch (a.registry) {
    case "crates":
      return `/api/v1/crates/${a.name}/${a.version}`;
    case "npm":
      return `/${a.name.replace("/", "%2f")}/${a.version}`;
    case "pypi":
      return `/pypi/${a.name}/${a.version}/json`;
    case "rubygems":
      return `/api/v2/rubygems/${a.name}/versions/${a.version}.json?platform=${encodeURIComponent(a.key ?? "")}`;
    default: {
      const exhaustive: never = a.registry;
      return exhaustive;
    }
  }
};

/** The URL whose answer says whether `a` is published. */
export const url = (a: Artifact, environment: Environment): Outcome<string> => {
  const origin = base(a.registry, environment);
  return origin.ok ? ok(`${origin.value}${path(a)}`) : origin;
};

export type Answer = { readonly status: number; readonly body: string };

/** One GET of `target` with `userAgent`, no redirect followed. */
export const get = async (target: string, userAgent: string = USER_AGENT): Promise<Outcome<Answer>> => {
  try {
    const response = await fetch(target, { headers: { "User-Agent": userAgent }, redirect: "manual" });
    return ok({ status: response.status, body: await response.text() });
  } catch (e) {
    return fail(`${target} failed: ${e instanceof Error ? e.message : String(e)}`);
  }
};

/** The file names a PyPI version JSON lists in `urls`. */
export const pypiFiles = (body: string): Outcome<readonly string[]> => {
  try {
    const parsed = JSON.parse(body) as { urls?: readonly { filename?: unknown }[] };
    return ok((parsed.urls ?? []).map((u) => u.filename).filter((f): f is string => typeof f === "string"));
  } catch {
    return fail("a body that isn't PyPI's version JSON");
  }
};

/** What `answer` from `target` says of `a`: 200 is published (on PyPI, only
 * when the version lists the file), 404 is missing, anything else fails,
 * naming the URL and the status. */
export const read = (a: Artifact, target: string, answer: Answer): Outcome<Status> => {
  if (answer.status === 404) return ok("missing");
  if (answer.status !== 200) return fail(`${target} answered ${answer.status}`);
  if (a.registry !== "pypi") return ok("published");
  const files = pypiFiles(answer.body);
  if (!files.ok) return fail(`${target} answered 200 with ${files.error}`);
  return ok(files.value.includes(a.key ?? "") ? "published" : "missing");
};

/** Whether `a` is published, asked once. */
export const status = async (a: Artifact, environment: Environment): Promise<Outcome<Status>> => {
  const target = url(a, environment);
  if (!target.ok) return target;
  const answer = await get(target.value);
  return answer.ok ? read(a, target.value, answer.value) : answer;
};

/** Prints `<script>: <error>` and exits 1. */
export const refuse = (script: string, error: string): never => {
  console.error(`${script}: ${error}`);
  process.exit(1);
};
