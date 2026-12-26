# Releasing

Every nmax package is published at one version, the release tag's, by the `Release` workflow through
[trusted publishers](glossary.md#trusted-publisher): short-lived OIDC tokens, no stored secrets. It publishes only
from a `v*` tag, in the GitHub environment `release`, after a maintainer approves.

Steps 1, 3 and 4 are only for a package name's first release; their text, and what to do after it, is in [the first release's
record](research/2026-12-13-first-release.md). `<version>` below is the release's version, such as `0.6.1`.

## Release workflow values

**Check this section against `.github/workflows/release.yml` before each release.** It's the source
of these values. Later steps repeat some of them (the four trusted-publisher fields, the account id, the job names), so
a change here changes those steps too.

| What | Value |
|---|---|
| Workflow file / display name | `release.yml` / `Release` |
| Trigger that publishes | a pushed tag matching `v*` |
| GitHub environment | `release` |
| Publish jobs | `publish-crates`, `publish-npm`, `publish-pypi`, `publish-rubygems` |
| Jobs after them | `verify-published`, then `github-release` |
| RubyGems account id (`owner` given to `configure-rubygems-credentials`) | `255136` |

Every trusted publisher gets the same four values:

| Field | Value |
|---|---|
| Repository owner / Organization or user | `techycorp` |
| Repository name | `nullius-maximus` |
| Workflow filename | `release.yml` |
| Environment | `release` |

## 1. A new package name on crates.io or npm

These registries configure a trusted publisher only on a package that exists, so a name's first publish is a
[placeholder version](glossary.md#placeholder-version) uploaded by hand, before its trusted publisher is set up
([step 1](research/2026-12-13-first-release.md#1-create-the-cratesio-and-npm-names-once), then a crate's trusted
publisher and PyPI's pending one: [step 2](research/2026-12-13-first-release.md#2-checks-before-anything-timed-the-first-releases-own)).

## 2. Checks before anything timed

Do these first: the steps after them start clocks (npm's 2 days, RubyGems' 12 hours). The gate CI runs is the fast tier
only, so check too that a run of `.github/workflows/slow-tiers.yml` on the release commit is green (the
[slow tier](glossary.md#slow-tier), the real tier and the Lean model; dispatch one with
`gh workflow run slow-tiers.yml`), and run `just real` locally for the claim that needs your SSH key.

1. **The version is set and the changelog dated,** first, so the dry run's commit holds them: every place
   `scripts/version-check` reads states `<version>` (the gate's version check fails otherwise), and `CHANGELOG.md`'s
   `## [Unreleased]` lines sit under a heading `## [<version>] - <the release date>`, landed on `master` through a
   pull request (`scripts/version-check` requires a `## [<version>]` section and accepts the dated heading). Changing
   `master` after step 2.2 means running the dry run again.

   ```sh
   grep -n '^## \[<version>\] - ' CHANGELOG.md    # one line, with the date
   ```

   There is no bump command; the version is edited by hand, then the generated files follow:

   - Edit the version in `Cargo.toml` (`[workspace.package]`) and `bindings/ruby/ext/nmax/Cargo.toml`, and every
     `=<old version>` in the two `[workspace.dependencies]` tables, `Cargo.toml`'s and `bindings/ruby/Cargo.toml`'s.
   - Edit the version in `bindings/node/package.json`, each `bindings/node/npm/*/package.json`,
     `bindings/ruby/lib/nmax/version.rb` and the `techycorp-nmax` line of `bindings/ruby/Gemfile.lock`.
   - Update both Cargo lockfiles, then the `THIRD-PARTY-NOTICES` files (they list nmax's own crates by version), and
     check:

     ```sh
     cargo update --workspace
     (cd bindings/ruby && cargo update --workspace)
     just notices
     scripts/version-check <version>
     ```

2. **The release dry run is green on `master`.** Start one (a dispatched run never publishes), find its id, and watch
   it to the end:

   ```sh
   gh workflow run release.yml --repo techycorp/nullius-maximus --ref master
   # a few seconds later; createdAt must be just now, or it's an older run:
   gh run list --repo techycorp/nullius-maximus --workflow release.yml --branch master --event workflow_dispatch \
     --limit 1 --json databaseId,createdAt,headSha
   gh run watch <databaseId> --repo techycorp/nullius-maximus --exit-status   # exits 0 only if the run succeeds
   ```

   node-pack dry-runs `npm publish` only for a version not yet on npm: for one already there it logs a warning per
   package (`... is already on npm; not publishing it again`) and checks nothing more, since npm refuses even a dry run
   of a published version.

   Its `headSha` is the commit to tag. This run is what proves `master`: a pull request runs the dry run only when it
   changes a [release input](glossary.md#release-input), Release isn't a required check, and nothing runs it on a push
   to `master` ([ADR 0005](decisions/0005-release-dry-run-on-release-inputs.md)).

3. **The `release` environment** (Settings → Environments → `release`):
   - required reviewer: `joenap`;
   - "Prevent self-review": off, so the person who pushes the tag can approve it;
   - deployment branches and tags: selected only, one rule, the tag pattern `v*`;
   - "Allow administrators to bypass configured protection rules": off, so the review binds admins too. If the check
     below prints `true`, stop: an admin could run the publish jobs without the review.

   From the command line:

   ```sh
   gh api repos/techycorp/nullius-maximus/environments/release \
     --jq '.protection_rules[] | select(.type == "required_reviewers") | {prevent_self_review, reviewers: [.reviewers[].reviewer.login]}'
   # {"prevent_self_review":false,"reviewers":["joenap"]}
   gh api repos/techycorp/nullius-maximus/environments/release --jq '.deployment_branch_policy'
   # {"custom_branch_policies":true,"protected_branches":false}
   gh api repos/techycorp/nullius-maximus/environments/release/deployment-branch-policies \
     --jq '[.branch_policies[] | "\(.type) \(.name)"]'
   # ["tag v*"]
   gh api repos/techycorp/nullius-maximus/environments/release --jq .can_admins_bypass
   # false
   ```

## 3. A new npm package's trusted publisher, at most 2 days before the tag

It expires if nothing is published within 2 days
([step 3](research/2026-12-13-first-release.md#3-npm-trusted-publishers-at-most-2-days-before-the-tag)).

## 4. A new gem's pending publisher, at most 12 hours before the tag

It expires 12 hours after it's created
([step 4](research/2026-12-13-first-release.md#4-rubygems-pending-publisher-at-most-12-hours-before-the-tag)).

## 5. Tag

1. Confirm `master`'s head is the commit whose dry run went green (step 2.2):

   ```sh
   git switch master && git pull --ff-only
   git rev-parse HEAD    # must equal the headSha from step 2.2
   ```

2. Tag it and push the tag:

   ```sh
   git tag -a v<version> -m "nmax <version>"
   git push origin v<version>
   ```

3. **Approve:** GitHub → Actions → the `Release` run for `v<version>` → **Review deployments** → tick `release` →
   **Approve and deploy**. The publish jobs wait for it. If they reach it at different times, GitHub asks again:
   approve each.
4. **Watch** the four publish jobs, then `verify-published` (it waits until every artifact in `release/expected.txt`
   is served), then `github-release`.

## 6. After the run

1. **npm's `latest` is the new version** for each package:

   ```sh
   for p in nmax-darwin-arm64 nmax-linux-arm64-gnu nmax-linux-x64-gnu nmax; do npm view "@techycorp/$p" dist-tags.latest --registry https://registry.npmjs.org/; done
   ```
2. **The GitHub release exists:** `gh release view v<version> --repo techycorp/nullius-maximus`.

## Recovery

- **A failed job:** re-run it with **Re-run failed jobs**.
  - A publish job re-run needs the `release` approval again.
  - Artifacts already published are skipped.
- **`publish-rubygems` fails at its credential step:** the pending publisher has likely expired or was made under the
  wrong account. Create it again (step 4), then re-run the job.
- **A crates-only partial release:** crates.io never takes a version twice, so crates already published stay.
  - If `publish-crates` stopped partway on a passing error (a timeout, the rate limit), re-run it: published crates
    are skipped.
  - If `verify-published` names a crate whose served bytes differ from the checked ones (A16), that version can't be
    completed on crates.io. Yank its crates (`cargo yank --version <version> <crate>`, each of the seven), fix the
    cause, and release the next patch version; npm, PyPI and RubyGems keep what they published.
  - crates.io also yanks from the web, with no yank token: the crate's versions page → ⋯ → Yank.
- **`publish-npm`'s Publish step fails to authenticate** (npm exchanges the OIDC token inside `npm publish`; there is
  no separate credential step): check whether the package's trusted publisher has expired (step 3).
  If it has, delete it, create it again, then re-run the job.

## Sources

The quotes the release rests on, from the subjects' own docs and code: [the record's
Sources](research/2026-12-13-first-release.md#sources).

## Assumptions

What the release relies on that no test or quote shows, `A<n>` ids included: [the record's
Assumptions](research/2026-12-13-first-release.md#assumptions).
