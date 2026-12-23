# Releasing

Every nmax package is published at one version, the release tag's, by the `Release` workflow through
[trusted publishers](glossary.md#trusted-publisher): short-lived OIDC tokens, no stored secrets. It publishes only
from a `v*` tag, in the GitHub environment `release`, after a maintainer approves.

The first release, 0.6.0 (2026-12-13), took [steps 1 to 4](#1-create-the-cratesio-and-npm-names-once) first. Later
releases start at [step 2](#2-checks-before-anything-timed): its checks, then [step 5](#5-tag), skipping every step
marked "first release only". `<version>` below is the release's version, such as `0.6.1`.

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

## 1. Create the crates.io and npm names (once)

crates.io and npm configure a trusted publisher on a package that already exists, so the first publish of each name is a
[placeholder version](glossary.md#placeholder-version), 0.0.0, uploaded with a token by hand. 0.6.0 itself comes from CI.
PyPI and RubyGems don't need this: their [pending publishers](glossary.md#pending-publisher) create the package on its
first publish.

**What's built.** `scripts/release/placeholders build <dir>` writes one placeholder per crate and npm line of
`release/expected.txt`. None holds code:

| Registry | Names | Files |
|---|---|---|
| crates.io | `nmax-core`, `nmax-html`, `nmax-fetch`, `nmax-source`, `nmax-macros`, `nmax`, `nullius-maximus` | `Cargo.toml` (version 0.0.0, MIT, the repository), `README.md` (the name is reserved; releases come from CI), `LICENSE`, `src/lib.rs` (a doc comment only) |
| npm | `@techycorp/nmax-darwin-arm64`, `@techycorp/nmax-linux-arm64-gnu`, `@techycorp/nmax-linux-x64-gnu`, `@techycorp/nmax` | `package.json` (version 0.0.0, MIT, the repository), `README.md`, `LICENSE` |

**Account.** The crates.io account must have a verified email address
(<https://crates.io/settings/profile>): crates.io refuses a publish made as a user without one, and a trusted publish has no
user ([Sources](#sources), crates.io), so this binds only these placeholders, not CI.

**Token.** Create one at <https://crates.io/settings/tokens>:
- scope `publish-new`, crates limited to the seven names;
- an expiry that outlasts the session below, which takes at least 20 minutes (tomorrow's date will do).

**Commands**, from the repository root:

```sh
just placeholders-dry-run                          # cargo publish --dry-run, npm publish --dry-run; uploads nothing
cargo login --registry crates-io                   # prompts for the token
npm login --registry https://registry.npmjs.org/   # as a member of the techycorp org who can publish
just placeholders-publish                          # publishes each placeholder
```

- **What `placeholders-publish` runs:** each `cargo publish --registry crates-io` and each
  `npm publish <dir> --access public --registry https://registry.npmjs.org/ --ignore-scripts`, through
  `scripts/release/publish-if-missing`. A name already published is skipped, so after any failure, run it again.
- **crates.io's new-crate limit:** a burst of 5, then 1 new crate per 10 minutes.
  - `nmax` and `nullius-maximus` fail with "You have published too many new crates in a short period of time".
  - Run `just placeholders-publish` again about 10 minutes after each such failure: twice, if the account published
    no other new crate that day.
- **npm:** it may ask for a one-time password per package, and tags each placeholder `latest` until 0.6.0 replaces it.
  - npm puts each package through its staged publishing first: observed 2026-12-13, for 0.6.0, each package showed a
    "Temporary Holding Version", 0.0.0-stage, before 0.0.0 appeared.
- **Refusals:** the script refuses under GitHub Actions, and refuses any version but 0.0.0.

**Then log out and revoke:**

```sh
cargo logout --registry crates-io
npm logout --registry https://registry.npmjs.org/
```

- crates.io: delete the token at <https://crates.io/settings/tokens>.
- npm: `npm logout` invalidates the token `npm login` made. Delete any other token at
  `https://www.npmjs.com/settings/<your user>/tokens`.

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

4. **PyPI's pending publisher** (first release only; registered 2026-12-11): <https://pypi.org/manage/account/publishing/>
   lists one for PyPI project `nmax` with the four values. If it's gone, add it again. A pending publisher doesn't
   reserve the name until its first publish, which turns it into the project's trusted publisher (step 6.2).
5. **crates.io's trusted publishers** (first release only; they don't expire): for each of the seven crates,
   `https://crates.io/crates/<crate>/settings` → Trusted Publishing → Add → GitHub, with the four values.

## 3. npm trusted publishers, at most 2 days before the tag

First release only. For each of the four packages: its settings on npmjs.com → Trusted Publisher → GitHub Actions:
- the four values;
- Allowed actions: tick `npm publish`, since the workflow publishes directly. Otherwise a new configuration allows only
  `npm stage publish`.
  - The form warns that "Allow npm publish" is "not recommended", because staged publishing is the default (observed
    2026-12-13). Tick it anyway: `release.yml` runs plain `npm publish`, not `npm stage publish`.

A configuration that hasn't published within 2 days expires. An expired one can't be edited: delete it and create it
again.

## 4. RubyGems pending publisher, at most 12 hours before the tag

First release only.

1. **Log in to rubygems.org as account `255136`,** the account id `release.yml` passes as `owner`. A pending publisher
   created under another account makes `publish-rubygems` fail after the other three registries have published,
   leaving a partial release. Check the id's handle, and compare it with the handle you're logged in as:

   ```sh
   curl -s https://rubygems.org/api/v1/profiles/255136.json
   ```

2. At <https://rubygems.org/profile/oidc/pending_trusted_publishers> → Create:

   | Field | Value |
   |---|---|
   | RubyGem name | `techycorp-nmax` |
   | Trusted publisher type | GitHub Actions |
   | Repository owner, Repository name, Workflow filename, Environment | the four values |
   | Workflow Repository Owner / Name | empty (`release.yml` calls no reusable workflow) |

A pending publisher expires 12 hours after it's created. Tag within that window, or create it again.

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

2. **First release only: the pending publishers are now regular trusted publishers:**
   - PyPI: <https://pypi.org/manage/project/nmax/settings/publishing/>;
   - RubyGems: the `techycorp-nmax` gem page → Trusted publishers;
   - each lists the four values, and the pending lists are empty.
3. **The GitHub release exists:** `gh release view v<version> --repo techycorp/nullius-maximus`.
4. **First release only, retire the placeholders.**
   - crates.io: yank 0.0.0 of each of the seven crates from the web, logged in: the crate's versions page
     (`https://crates.io/crates/<crate>/versions`) → ⋯ → Yank. No yank token is needed (observed 2026-12-13, after
     0.6.0's release run 49130490007). With a token scoped `yank` instead, `cargo login` as in step 1, then:

     ```sh
     for c in nmax-core nmax-html nmax-fetch nmax-source nmax-macros nmax nullius-maximus; do cargo yank --registry crates-io --version 0.0.0 "$c"; done
     cargo logout --registry crates-io
     ```

   - npm: deprecate both 0.0.0 and staged publishing's 0.0.0-stage (step 1). `npm login` as in step 1, then:

     ```sh
     for p in nmax-darwin-arm64 nmax-linux-arm64-gnu nmax-linux-x64-gnu nmax; do for v in 0.0.0 0.0.0-stage; do npm deprecate --registry https://registry.npmjs.org/ "@techycorp/$p@$v" "placeholder; use 0.6.0 or later"; done; done
     npm logout --registry https://registry.npmjs.org/
     ```

   Revoke any token as in step 1.
5. **First release only, lock npm to trusted publishing:** for each of the four packages, Settings → Publishing access
   → "Require two-factor authentication and disallow tokens" → Update Package Settings.
   - Left off for now after 0.6.0, on the maintainer's decision (2026-12-13).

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
  - crates.io also yanks from the web, with no yank token: the crate's versions page → ⋯ → Yank (step 6.4).
- **`publish-npm`'s Publish step fails to authenticate** (npm exchanges the OIDC token inside `npm publish`; there is
  no separate credential step): check whether the package's trusted publisher has expired (step 3).
  If it has, delete it, create it again, then re-run the job.

## Sources

Each quote is from the subject's own docs or code, at a pinned commit and line:

- cargo
  - [`cargo-publish.md` L27-L29](https://github.com/rust-lang/cargo/blob/5f94df4789f005f9a352888e8355ffc645b7ed0e/doc/man/cargo-publish.md#L27-L29), at Rust 1.99.1's cargo
    (`release.yml`'s [Q9]): "The client will poll waiting for the package to appear in the index, and may timeout. In
    that case, you will need to check for completion manually. This timeout does not affect the upload."
- crates.io
  - [`src/controllers/krate/publish.rs` L256-L258, L915](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/src/controllers/krate/publish.rs#L256-L258): a publish authenticated as
    a user needs `Email::verified_for_user`, else "A verified email address is required to publish crates to
    crates.io."
  - [the same file, L70-L75](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/src/controllers/krate/publish.rs#L70-L75): `AuthType::TrustPub(_) => None`, a trusted publish's
    user.
  - [trusted-publishing page L74](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/svelte/src/routes/docs/trusted-publishing/+page.svelte#L74):
    "Your crate must already be published to crates.io (initial publish requires an API token)".
  - [the same page, L90-L96](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/svelte/src/routes/docs/trusted-publishing/+page.svelte#L90-L96):
    the GitHub fields "Repository owner", "Repository name", "Workflow filename", "Environment".
  - [`src/rate_limiter.rs` L27, L35, L52](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/src/rate_limiter.rs#L27-L52):
    `LimitedAction::PublishNew => 10 * 60`, burst `LimitedAction::PublishNew => 5`, and the message "You have
    published too many new crates in a short period of time".
- mise, at `383f858`, the 2026.11.14 release `scripts/mise-pinned` and the workflows pin (read from its tarball and
  checked by `just real`, 2026-12-13); each a source claim in `crates/nmax/tests/mise.rs`
  - [`settings.toml` L2206](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/settings.toml#L2206):
    "Installs in this mode do not update lockfiles.", which the release jobs' Clean tree steps rely on.
  - [`docs/dev-tools/mise-lock.md` L285](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md#L285):
    the row for `mise install node@24.11.0`, whose last cell is "No (a one-off install outside the config)": the
    other Rubies, installed by version, leave `mise.lock` as it is.
  - [the same file, L563-L564](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md#L563-L564):
    "mise compares a marked checksum with the file after a real download, as it does" / "any checksum, but never uses
    it to reuse a kept download.", for cargo-about's `checksum_source = "mise-versions"` entries.
  - [the same file, L591-L592](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md#L591-L592):
    "verifies what mise downloads, not what is already on disk" and "restored CI cache or a shared extraction store is
    trusted as is."
  - [`src/lockfile.rs` L223, L1881](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/lockfile.rs#L223):
    `pub const CURRENT_LOCKFILE_VERSION: u32 = 4;` and "unsupported lockfile version {lockfile_version}; this mise
    supports up to version {CURRENT_LOCKFILE_VERSION}".
  - [`src/plugins/core/ruby.rs` L902, L910](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs#L902-L910)
    and [`docs/dev-tools/mise-lock.md` L598](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md#L598):
    "// No precompiled available, fall through to compile from source", then
    `self.install_cmd(ctx, &tv).await?.execute()?;`, and "such as Ruby, the lockfile doesn't vouch for the compiled
    output, and a tool".
  - [`src/backend/static_helpers.rs` L1172](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/backend/static_helpers.rs#L1172),
    [`src/plugins/core/ruby.rs` L686, L694-L695, L709-L710, L718](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs#L686-L718)
    and [`src/plugins/core/ruby_lock.rs` L236](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby_lock.rs#L236):
    the locked checksum only at the locked URL, the fallback "locked build revision {tag} not found, finding latest",
    the release digest check, and the attestation check ("Ok(false) if skipped"), reused instead when the lock's entry
    at that URL has a checksum and provenance (`reuse_provenance`).
  - [`settings.toml` L434, L447](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/settings.toml#L434-L447):
    "Directories where mise stops searching parent directories for config files." and `env = "MISE_CEILING_PATHS"`,
    which `scripts/mise-lock` sets to the repo root's parent.
  - [`docs/security.md` L67-L68](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/security.md#L67-L68):
    "Anything else needs trust, including tool option tables, `[env]`, `[hooks]`," / "`[settings]`, `[tool_alias]`
    and `include`.", why `mise.toml` stays to plain `[tools]` versions.
  - [the same file, L78, L81](https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/security.md#L78-L81):
    "Until that config is trusted, the lockfile only pins versions and checksums:" and "where the backend normally
    would instead of the lockfile's URLs and": on a machine that never ran `mise trust` here, unlike CI.
- mise-action, at `924e7c5`, the commit `release.yml` pins (read through GitHub's contents API on 2026-12-12)
  - [`src/index.ts` L1059-L1072](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts#L1059-L1072): `verifyDownloadedMiseAsset` begins
    `if (core.getInput('sha256')) {` then `return`, before "The signed packslip is the primary assertion." and
    `await verifyAgainstPackslip(`, so with `sha256` set the downloaded asset gets none of its checks, the signed
    packslip among them.
  - [the same file, L736-L744](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts#L736-L744): `const want = core.getInput('sha256')`,
    `const fileBuffer = await fs.promises.readFile(miseBinPath)`, and on a different hash "SHA256 mismatch: expected
    ${want}, got ${got} for ${miseBinPath}".
  - [`action.yml` L187](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/action.yml#L187):
    `main: dist/index.js`, the file the runner runs; each quote below is in both it and `src/` (read 2026-12-13).
  - [`src/install-args.ts` L12, L14](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/install-args.ts#L12-L14)
    ([`dist/index.js` L140967, L140969](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js#L140967-L140969)):
    `...(useLocked && !hasLocked ? ['--locked'] : []),` then `...(args ? [args] : [])`, so `install_args` follows the
    `--locked` the action adds itself, which it leaves out when `install_args` already holds one.
  - [`src/index.ts` L1551](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts#L1551)
    ([`dist/index.js` L142176](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js#L142176)):
    ``return exec.exec(`mise ${args}`, [], {`` (``return exec(`mise ${args}`, [], {`` in `dist/`), the install
    command those arguments make.
  - [`src/index.ts` L1619](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts#L1619)
    ([`dist/index.js` L142241](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js#L142241)):
    `return hasMiseLockFile(getCwd())`, the auto-detection that adds `--locked` once `mise.lock` exists;
    `release.yml` and the setup-mise action (`ci.yml`, `cache-warm.yml`, `slow-tiers.yml`) give `--locked` themselves
    so it can't turn off unseen.
  - [`src/index.ts` L381, L383, L410-L411](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts#L381-L411)
    ([`dist/index.js` L141288, L141290, L141312-L141313](https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js#L141288-L141313)):
    "Export a default only when the caller has not already set it.", `if (!process.env[k]) {`, then
    `set('MISE_TRUSTED_CONFIG_PATHS', process.cwd())` and `set('MISE_YES', '1')`, which the real tier's mise claims
    set too.
- npm
  - [trusted publishers page L37-L53](https://github.com/npm/documentation/blob/98bb17872b276e8bbae8637c62cdcf65e8f63b3b/content/packages-and-modules/securing-your-code/trusted-publishers.mdx#L37-L53):
    the package's settings → "Trusted Publisher", and the GitHub Actions fields "Organization or user", "Repository",
    "Workflow filename", "Environment name", "Allowed actions".
  - [the same page, L92](https://github.com/npm/documentation/blob/98bb17872b276e8bbae8637c62cdcf65e8f63b3b/content/packages-and-modules/securing-your-code/trusted-publishers.mdx#L92):
    "Configurations created after Sep 03, 2026 are automatically set to allow `npm stage publish`, and you can choose
    whether to also permit direct publishing with `npm publish`."
  - [the same page, L232-L234](https://github.com/npm/documentation/blob/98bb17872b276e8bbae8637c62cdcf65e8f63b3b/content/packages-and-modules/securing-your-code/trusted-publishers.mdx#L232-L234):
    - "must complete its first successful publish within 2 days";
    - "If the configuration is not validated within 2 days, it expires and can no longer be used or edited. To
      continue using trusted publishing, delete the expired configuration, create a new one".
  - [the same page, L241-L244](https://github.com/npm/documentation/blob/98bb17872b276e8bbae8637c62cdcf65e8f63b3b/content/packages-and-modules/securing-your-code/trusted-publishers.mdx#L241-L244):
    "**Settings** → **Publishing access**", "Require two-factor authentication and disallow tokens", "**Update Package
    Settings**".
  - [`npm logout` L14](https://github.com/npm/cli/blob/7ea10560f3c096d44c241c756e262d78769f5f38/docs/lib/content/commands/npm-logout.md#L14):
    "This will invalidate the token everywhere you're using it, not just for the current environment."
- PyPI
  - [pending publishers L13](https://github.com/pypi/warehouse/blob/cdf1d771afffa87a0b465587346c517a7a5b0bf9/docs/user/trusted-publishers/creating-a-project-through-oidc.md#L13):
    "that will *create* the project when used for the first time".
  - [the same page, L30-L31](https://github.com/pypi/warehouse/blob/cdf1d771afffa87a0b465587346c517a7a5b0bf9/docs/user/trusted-publishers/creating-a-project-through-oidc.md#L30-L31):
    "A \"pending\" publisher does **not** create a project or reserve a project's name **until** it is actually used to
    publish."
- RubyGems
  - [trusted publishing guide L119-L121](https://github.com/rubygems/guides/blob/42023fe1c173d6dbfa301e87e9d0e3d8a27bcf7c/trusted-publishing.md#L119-L121):
    "you'll also need to specify a gem name", and the pending trusted publisher page's address.
  - [the same guide, L133](https://github.com/rubygems/guides/blob/42023fe1c173d6dbfa301e87e9d0e3d8a27bcf7c/trusted-publishing.md#L133):
    "If your workflow uses a reusable workflow from another repository, you'll also need to fill in the optional
    \"Workflow Repository Owner\" and \"Workflow Repository Name\" fields."
  - [the same guide, L140](https://github.com/rubygems/guides/blob/42023fe1c173d6dbfa301e87e9d0e3d8a27bcf7c/trusted-publishing.md#L140):
    "After its first successful push, it will be converted to a \"normal\" trusted publisher for the new gem".
  - [pending publishers controller L34](https://github.com/rubygems/rubygems.org/blob/c0e06a8e2f4a04b8c783b2f65423f2e4fd86c712/app/controllers/oidc/pending_trusted_publishers_controller.rb#L34):
    `expires_at: 12.hours.from_now`.
  - The form:
    [`config/locales/en.yml` L103](https://github.com/rubygems/rubygems.org/blob/c0e06a8e2f4a04b8c783b2f65423f2e4fd86c712/config/locales/en.yml#L103)
    has `rubygem_name: RubyGem name`, and
    [`new_view.rb` L30-L31](https://github.com/rubygems/rubygems.org/blob/c0e06a8e2f4a04b8c783b2f65423f2e4fd86c712/app/views/oidc/pending_trusted_publishers/new_view.rb#L30-L31)
    has the `trusted_publisher_type` select.
  - [API guide L557-L572](https://github.com/rubygems/guides/blob/42023fe1c173d6dbfa301e87e9d0e3d8a27bcf7c/rubygems-org-api.md#L557-L572):
    `/api/v1/profiles/[USER HANDLE|USER ID]` returns `id` and `handle`; "The same user can be requested by id".
  - [`configure-rubygems-credentials` action.yml L29-L31](https://github.com/rubygems/configure-rubygems-credentials/blob/c6ca7f4bac0e29c9bde8eeae0a0a986b27efa05f/action.yml#L29-L31),
    at `c6ca7f4`, the commit `release.yml` pins (its [Q6]): `owner`, "The ID of the RubyGems.org account that owns the gem."
    (read at that commit through GitHub's contents API on 2026-12-12; the same lines at `7da9b77`).
- GitHub
  - [environments reference L28](https://github.com/github/docs/blob/9fb65586695730468eb620cc391d312f00094793/content/actions/reference/workflows-and-actions/deployments-and-environments.md#L28):
    "If you enable this setting, users who initiate a deployment cannot approve the deployment job, even if they are a
    required reviewer."

## Assumptions

Facts the release relies on that no test against the real subject checks and no pinned quote states. Each says how
it was formed. Ids `A<n>` are those of P2's release plan, which `.github/workflows/release.yml`'s comments cite.

### Registries and GitHub

Not checked against the registries' docs:
- **Names free:** every name in `release/expected.txt` was unregistered on 2026-12-12 (crates.io, npm, PyPI and
  RubyGems answered 404), and the npm org `techycorp` existed.
- **Environment settings:** the `release` environment matched step 2.3 on 2026-12-12 (observed through the API),
  `can_admins_bypass` false after the user turned the bypass off that day.
- **crates.io tokens:**
  - the scope names are `publish-new` and `yank`;
  - a token's crate scope can name crates that don't exist yet. If the form refuses, leave the crate scope empty.
- **Yank and deprecate:** `cargo yank --version 0.0.0` and `npm deprecate <name>@0.0.0` act on that one version only,
  not on 0.6.0.
- **GitHub approvals:**
  - the deployment review may come once per batch of jobs reaching the `release` environment;
  - a re-run publish job needs approving again.
- **RubyGems UI:**
  - the "Trusted publisher type" label is Rails' default for its field;
  - the gem page's sidebar shows "Trusted publishers" (guide L32, for gem owners);
  - the account menu shows the logged-in handle.
- **npm provenance:** npm's trusted publishers page ([L266 and L276-L284](https://github.com/npm/documentation/blob/98bb17872b276e8bbae8637c62cdcf65e8f63b3b/content/packages-and-modules/securing-your-code/trusted-publishers.mdx#L264-L284), the
  section appears twice in the file, so it isn't quoted as a source) says a trusted publish from GitHub Actions
  generates provenance when the repository and the package are public; `techycorp/nullius-maximus` is public
  (2026-12-12). Nothing checks the attestation after a publish.
- **Download URLs:** `scripts/release/fetch-served` downloads crates from `/api/v1/crates/<name>/<version>/download`,
  npm tarballs from `/<name>/-/<base>-<version>.tgz`, wheels from the `urls[]` of PyPI's
  `/pypi/<name>/<version>/json`, and gems from `/downloads/<file>`. Untested until a real tag: a dry run never
  publishes. fetch-served takes a wheel url only under `https://files.pythonhosted.org/`, where PyPI's JSON for
  maturin 1.16.0 listed all 14 of its files (2026-12-12).

### Release pipeline

Observed in the release dry runs on 2026-12-12: run 49042023826 (dry run 1), 49042894745 (dry run 2),
49044963170 (dry run 3) and 49049796676 (dry run 4).
- **A7, the setup's exports reach the gem build:** rb-sys-dock runs `<setup> && bundle exec rake native:<platform> gem`
  in one shell (rb_sys 0.9.126, `exe/rb-sys-dock`, read, not quoted). Dry runs 2 and 3 built the three Linux gems
  and all 16 gem smokes passed.
- **A8, the aarch64 cross gcc:** the image's aarch64 cross gcc has the gcc 9.4 bug that the x86_64 gcc has
  ([outpunch, build-platform-gem.sh](https://github.com/techycorp/outpunch/blob/6f4065d828687c805b752b15061f942be421fe09/bindings/ruby/scripts/build-platform-gem.sh):
  "# The image's gcc 9.4 miscompiles memcmp at -O2 (GCC bug 95189), which the TLS crypto library refuses."), and
  `gcc-10-aarch64-linux-gnu` fixes it. Not checked that the bug exists there; with the fix, dry runs 2 and 3 built the
  aarch64-linux gem and its smokes passed.
- **A14, the gem glibc floor 2.31:** the rb-sys-dock images' glibc. Settled: dry run 4's artifact-check passed with
  `GEM_GLIBC_FLOOR` 2.31 over the two Linux gems. That the gems need no less than 2.31 is not known.
- **A15, `cargo package --locked -p` the seven crates:** packages and verifies them against their unpublished siblings
  on the pinned toolchain. crates-package passed in dry runs 2 to 4.
- **A16, `cargo publish` uploads the checked bytes:** `cargo publish` packages each crate again rather than uploading
  the file artifact-check checked. publish-crates' Same crates step repackages the seven
  (`cargo package --locked --no-verify`) and refuses before its auth step unless each has the [artifact manifest](glossary.md#artifact-manifest)'s sha256;
  artifact-check does the same on macOS in every dry run. Still assumed: that `cargo publish -p <crate> --locked
  --no-verify` uploads the bytes `cargo package` wrote just before, and that `nullius-maximus`'s packaged
  `Cargo.lock` keeps the same checksums once its siblings come from the real index instead of the unpublished ones
  (each is a sibling's `.crate` sha256, so it holds while their bytes do). If it fails, `verify-published` refuses
  after the crates are live: [Recovery](#recovery).
- **rb-sys-dock's rustup:** in its container rustup follows the repo's `rust-toolchain.toml`. Dry run 1's aarch64
  gem failed with "can't find crate for `core`" until the setup added the target; in dry runs 2 and 3 `rustup target
  add` installed the pinned toolchain first. The container's rustup version is the image's, not recorded.
- **Container jobs:** the checkout is at `/__w/nullius-maximus/nullius-maximus` and `HOME` is `/github/home`, as seen
  in dry runs 2 and 3; `BUILD_ROOTS` names the checkout.
- **The manylinux_2_28 images:** the two digests in `release.yml` are those quay.io lists for tag `2026.11.27-1`
  (`/api/v1/repository/pypa/manylinux_2_28_<arch>/tag/`, 2026-12-12); nothing checks that link again. That a pull by
  `@sha256:` verifies the content whatever tag sits beside it is assumed (Docker's behaviour), not checked here.
- **mise 2026.11.14:** each `MISE_SHA256_*` is the raw binary's line in that release's `SHASUMS256.txt`; our own hash
  of the linux-x64 raw binary agreed, and so did the CI pull request's (2026-12-12). A reviewer checked the file's
  minisign signature against the key in mise-action and hashed the binary extracted from each `.tar.gz` and
  `.tar.zst` (review batch 6, 2026-12-12). What mise-action does with `sha256` set is under
  [Sources](#sources), mise-action. Our hash of the macos-arm64 raw binary, downloaded by `scripts/mise-pinned`, agreed
  too (2026-12-13).
- **mise's download URL:** `scripts/mise-pinned` downloads
  `https://github.com/jdx/mise/releases/download/v2026.11.14/mise-v2026.11.14-<platform>`, the asset names
  `gh api repos/jdx/mise/releases/tags/v2026.11.14` listed (2026-12-13). A wrong URL fails on the sha256.
- **`mise.lock`:** every tool in `mise.toml` is locked (version, URL and sha256 per platform) and every mise-action
  that installs does so with `--locked` (gem-darwin's, with `install: false`, runs `mise install --locked ruby@3.3.5`
  itself). Not locked: the other Rubies, installed by version (gem-darwin's ABIs). The lock's
  checksum doesn't reach a Ruby built from source (3.1.7, by ruby-build). For a precompiled Ruby (3.3.5), mise
  compares the locked checksum only when the build it resolves is at the locked URL; if that build revision is gone it
  takes the newest one, still checked against the release's digest and its GitHub artifact attestation, but not
  pinned by the lock (mise's `src/plugins/core/ruby.rs` and `ruby_lock.rs` at 2026.11.14, read 2026-12-13).
- **The lock's two passes:** `scripts/mise-lock` runs `mise lock --platform linux-x64,linux-arm64,macos-arm64`, then
  a plain `mise lock`, which adds the musl and baseline variants; after both, an unlocked `mise install` of every tool
  and another `mise lock` leave the file as it is. A version named on the command line that the lock doesn't hold is
  refused under `--locked`, which is why the other Rubies install without it. Seen with mise 2026.11.14 on
  macos-arm64, isolated dirs, 2026-12-13. Both are assumptions in `crates/nmax/tests/mise.rs`.
- **Another mise:** mise 2026.12.4's `mise lock --check` reports problems on the very file its own `mise lock` writes,
  and its unlocked install adds a `url_api` line to bun's macos-arm64 entry (macos-arm64, 2026-12-13). So the lock is
  written only by the workflows' mise, through `scripts/mise-pinned`, and `mise lock --check` is not a gate check.
- **Stale lock entries:** mise 2026.11.14's `mise lock --check` exits 0 with a tool still locked after it left
  `mise.toml` (2026-12-13); `tests/mise_lock.rs` catches it instead.
- **rustup-init 1.29.3:** the two sha256 values in `release.yml` are the published `.sha256` files'; our own hash of
  each download agreed (2026-12-12).
- **npm's refusal of a published version:** `npm publish --dry-run` of a version already on npm fails, with
  `npm error You cannot publish over the previously published versions: 0.6.0.` and exit code 1 (node-pack in run
  49214820784, 2026-12-14, with node 26.13.0 as its log shows, so npm 11.20.0, the npm that
  <https://nodejs.org/dist/index.json> lists for node v26.13.0; the run doesn't print npm's version). So node-pack's dry run goes through `publish-if-missing`, which skips a version the registry
  answers 200 for; its step fails on any non-zero exit of npm, assumed for every other npm error (only this one was
  seen).
- **A version unpublished from npm:** the registry answers 404 for it, yet npm refuses to reuse its number, so
  `publish-if-missing` would run node-pack's dry run for it and the step would go red. Not seen; accepted, since the
  red is visible and the version must be bumped anyway.
- **npm's tarball argument:** npm reads `dist/a.tgz` as the GitHub repo `dist/a.tgz` and fails to fetch it; a
  `./dist/` path is read as a file. Seen in dry run 2's node-pack.
- **The commit compiled in:** the darwin wheel of dry run 3 held `0.6.0commit<sha>features`, the commit followed by
  another literal; the Linux wheels' and gem bundles' layouts are not checked. artifact-check and repack-gem refuse
  only a commit followed by `-dirty`.
- **No SBOM in the wheels:** maturin 1.16.0's Rust SBOM named every workspace crate by its build-machine path, so it
  is off (`[tool.maturin.sbom] rust = false`). Dry run 4's wheels, darwin and both Linux containers, passed
  artifact-check's file list, which names no SBOM. A clean SBOM is a follow-up.
