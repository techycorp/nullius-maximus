# Releasing

Every nmax package is published at one version, the release tag's, by `.github/workflows/release.yml` through
[trusted publishers](glossary.md#trusted-publisher): short-lived OIDC tokens, no stored secrets. The workflow publishes
only from a `v*` tag, in the GitHub environment `release`, which needs a maintainer's approval.

The first release, 0.6.0, needs four steps by hand first, in this order. Later releases need only
[Cutting a release](#cutting-a-release).

## 1. Create the crates.io and npm names (once)

crates.io and npm configure a trusted publisher on a package that already exists, so the first publish of each name is a
[placeholder version](glossary.md#placeholder-version), 0.0.0, uploaded with a token by hand. 0.6.0 itself comes from CI.
PyPI and RubyGems don't need this: their [pending publishers](glossary.md#pending-publisher) create the project on its
first publish.

**What's built.** `scripts/release/placeholders build <dir>` writes one placeholder per crate and npm line of
`release/expected.txt`. None holds code:

| Registry | Names | Files |
|---|---|---|
| crates.io | `nmax-core`, `nmax-html`, `nmax-fetch`, `nmax-source`, `nmax-macros`, `nmax`, `nullius-maximus` | `Cargo.toml` (version 0.0.0, MIT, the repository), `README.md` (the name is reserved; releases come from CI), `LICENSE`, `src/lib.rs` (a doc comment only) |
| npm | `@techycorp/nmax-darwin-arm64`, `@techycorp/nmax-linux-arm64-gnu`, `@techycorp/nmax-linux-x64-gnu`, `@techycorp/nmax` | `package.json` (version 0.0.0, MIT, the repository), `README.md`, `LICENSE` |

**Commands**, from the repository root:

```sh
just placeholders-dry-run    # builds them, runs cargo publish --dry-run and npm publish --dry-run; uploads nothing
cargo login                  # prompts for a crates.io API token
npm login                    # logs in to npmjs.com as a member of the techycorp org who can publish
just placeholders-publish    # builds them and publishes each one
cargo logout
npm logout
```

- **The token for `cargo login`:** create it at <https://crates.io/settings/tokens> with the `publish-new` scope,
  limited to the seven crate names, and a short expiry.
- **What `placeholders-publish` runs:** each `cargo publish --registry crates-io` and each
  `npm publish <dir> --access public --registry https://registry.npmjs.org/ --ignore-scripts`, through
  `scripts/release/publish-if-missing`.
  - A name already published is skipped, so after a failure (a rate limit, a mistyped OTP) run it again.
  - npm may ask for a one-time password per package.
  - npm tags each placeholder `latest`, until 0.6.0 replaces it.
- **Refusals:** the script refuses under GitHub Actions, and refuses any version but 0.0.0.
- **Afterwards, revoke the tokens:**
  - crates.io: delete the token at <https://crates.io/settings/tokens>.
  - npm: `npm logout` invalidates the token `npm login` made; delete any token left at
    `https://www.npmjs.com/settings/<your user>/tokens`.

## 2. Set up the trusted publishers

Every registry gets the same four values. Enter them exactly:

| Field | Value |
|---|---|
| Repository owner / Organization or user | `techycorp` |
| Repository name | `nullius-maximus` |
| Workflow filename | `release.yml` |
| Environment | `release` |

- **crates.io, once per crate (all seven):** `https://crates.io/crates/<crate>/settings` → Trusted Publishing → Add →
  GitHub, with the four values.
- **npm, once per package (all four), at most 2 days before the tag:**
  - Where: the package's settings on npmjs.com → Trusted Publisher → GitHub Actions, with the four values.
  - Allowed actions: tick `npm publish`, since the workflow publishes directly; a new configuration allows only
    `npm stage publish` otherwise.
  - Timing: a configuration that hasn't published within 2 days expires, so do this on the day of the tag, or the day
    before.
- **PyPI (registered 2026-12-11; check it):** <https://pypi.org/manage/account/publishing/> lists a pending publisher
  with PyPI project name `nmax` and the four values. If it's gone, add it again with those values. A pending publisher
  doesn't reserve the name until its first publish.
- **RubyGems:** step 3.

## 3. Create the RubyGems pending publisher, just before the tag

At <https://rubygems.org/profile/oidc/pending_trusted_publishers> → Create:

| Field | Value |
|---|---|
| Gem name | `techycorp-nmax` |
| Repository owner | `techycorp` |
| Repository name | `nullius-maximus` |
| Workflow filename | `release.yml` |
| Environment | `release` |
| Workflow Repository Owner / Name | empty (`release.yml` calls no reusable workflow) |

Create it right before the tag. The one registered on 2026-12-11 was expected to lapse within about 12 hours, and
RubyGems' guide doesn't say how long one lasts. After the first push, it becomes the gem's trusted publisher.

## 4. Cutting a release

1. The release dry run is green on `master`: the `release` workflow's run on the PR that last touched a build input,
   or `gh workflow run release.yml --ref master`. Neither publishes.
2. Steps 2 and 3 are done (first release only; npm's within its 2 days).
3. Tag the merged `master` commit and push the tag:

   ```sh
   git switch master && git pull --ff-only
   git tag -a v0.6.0 -m "nmax 0.6.0"
   git push origin v0.6.0
   ```

4. Approve: GitHub → Actions → the `release` run for `v0.6.0` → **Review deployments** → tick `release` → **Approve
   and deploy**. The four publish jobs wait on it. If they reach it at different times, GitHub asks again: approve
   each.
5. Watch the rest of the run:
   - the four `publish-*` jobs;
   - `verify-published`, which waits until every artifact in `release/expected.txt` is served;
   - `github-release`.
   A failed job can be re-run with **Re-run failed jobs**: an artifact already published is skipped.
6. First release only, after `verify-published` passes: retire the placeholders.
   - Log in again as in step 1. The crates.io token needs the `yank` scope.
   - Run:

     ```sh
     for c in nmax-core nmax-html nmax-fetch nmax-source nmax-macros nmax nullius-maximus; do cargo yank --version 0.0.0 "$c"; done
     for p in nmax-darwin-arm64 nmax-linux-arm64-gnu nmax-linux-x64-gnu nmax; do npm deprecate "@techycorp/$p@0.0.0" "placeholder; use 0.6.0 or later"; done
     cargo logout && npm logout
     ```

   - Revoke both tokens as in step 1.

## Sources

The steps above rely on these quotes, each from the registry's own docs at a pinned commit:

- crates.io's trusted-publishing page, prerequisites
  ([rust-lang/crates.io@bc85daf](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/svelte/src/routes/docs/trusted-publishing/+page.svelte)):
  - "Your crate must already be published to crates.io (initial publish requires an API token)".
  - The GitHub fields: "Repository owner", "Repository name", "Workflow filename", "Environment".
- npm's trusted publishers page
  ([npm/documentation@98bb178](https://github.com/npm/documentation/blob/98bb17872b276e8bbae8637c62cdcf65e8f63b3b/content/packages-and-modules/securing-your-code/trusted-publishers.mdx)):
  - "Navigate to your package settings on [npmjs.com](https://www.npmjs.com) and find the \"**Trusted Publisher**\" section."
  - The fields: "Organization or user", "Repository", "Workflow filename", "Environment name", "Allowed actions".
  - "Configurations created after Sep 03, 2026 are automatically set to allow `npm stage publish`, and you can choose
    whether to also permit direct publishing with `npm publish`."
  - "A newly created trusted publisher configuration must complete its first successful publish within 2 days."
- PyPI's pending publishers
  ([pypi/warehouse@cdf1d77](https://github.com/pypi/warehouse/blob/cdf1d771afffa87a0b465587346c517a7a5b0bf9/docs/user/trusted-publishers/creating-a-project-through-oidc.md)):
  - "you can configure a \"pending\" publisher that will *create* the project when used for the first time".
  - "A \"pending\" publisher does **not** create a project or reserve a project's name **until** it is actually used to
    publish."
- npm's `npm logout` page
  ([npm/cli@7ea1056](https://github.com/npm/cli/blob/7ea10560f3c096d44c241c756e262d78769f5f38/docs/lib/content/commands/npm-logout.md)):
  "This will invalidate the token everywhere you're using it, not just for the current environment."
- RubyGems' trusted publishing guide
  ([rubygems/guides@42023fe](https://github.com/rubygems/guides/blob/42023fe1c173d6dbfa301e87e9d0e3d8a27bcf7c/trusted-publishing.md)):
  - "To configure a pending trusted publisher, go to your [pending trusted publisher page](https://rubygems.org/profile/oidc/pending_trusted_publishers)".
  - "except that you'll also need to specify a gem name".
  - "After its first successful push, it will be converted to a \"normal\" trusted publisher for the new gem".

Assumptions, not checked against the registries' docs:
- **Names free:** every name in `release/expected.txt` was unregistered on 2026-12-12 (crates.io, npm, PyPI and
  RubyGems answered 404), and the npm org `techycorp` existed.
- **RubyGems lifetime:** a RubyGems pending publisher lapses about 12 hours after it's created.
- **Approvals:** GitHub's deployment review may need one approval per batch of jobs reaching the `release` environment.
- **crates.io token scopes:** the scope names, `publish-new` and `yank`.
