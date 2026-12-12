# Releasing

Every nmax package is published at one version, the release tag's, by the `Release` workflow through
[trusted publishers](glossary.md#trusted-publisher): short-lived OIDC tokens, no stored secrets. It publishes only
from a `v*` tag, in the GitHub environment `release`, after a maintainer approves.

The first release, 0.6.0, needs [steps 1 to 4](#1-create-the-cratesio-and-npm-names-once) first. Later releases
start at [step 2](#2-checks-before-anything-timed): its checks, then [step 5](#5-tag).

## Release workflow values

**Check this section against the merged `.github/workflows/release.yml` before the first release.** It's the source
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

Do these first: the steps after them start clocks (npm's 2 days, RubyGems' 12 hours).

1. **The release dry run is green on `master`.** Start one (a dispatched run never publishes), find its id, and watch
   it to the end:

   ```sh
   gh workflow run release.yml --repo techycorp/nullius-maximus --ref master
   # a few seconds later; createdAt must be just now, or it's an older run:
   gh run list --repo techycorp/nullius-maximus --workflow release.yml --branch master --event workflow_dispatch \
     --limit 1 --json databaseId,createdAt,headSha
   gh run watch <databaseId> --repo techycorp/nullius-maximus --exit-status   # exits 0 only if the run succeeds
   ```

   Its `headSha` is the commit to tag.

2. **The `release` environment** (Settings → Environments → `release`):
   - required reviewer: `joenap`;
   - "Prevent self-review": off, so the person who pushes the tag can approve it;
   - deployment branches and tags: selected only, one rule, the tag pattern `v*`.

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
   ```

3. **PyPI's pending publisher** (registered 2026-12-11): <https://pypi.org/manage/account/publishing/> lists one for
   PyPI project `nmax` with the four values. If it's gone, add it again. A pending publisher doesn't reserve the name
   until its first publish.
4. **crates.io's trusted publishers** (first release only; they don't expire): for each of the seven crates,
   `https://crates.io/crates/<crate>/settings` → Trusted Publishing → Add → GitHub, with the four values.

## 3. npm trusted publishers, at most 2 days before the tag

First release only. For each of the four packages: its settings on npmjs.com → Trusted Publisher → GitHub Actions:
- the four values;
- Allowed actions: tick `npm publish`, since the workflow publishes directly. Otherwise a new configuration allows only
  `npm stage publish`.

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

1. Confirm `master`'s head is the commit whose dry run went green (step 2.1):

   ```sh
   git switch master && git pull --ff-only
   git rev-parse HEAD    # must equal the headSha from step 2.1
   ```

2. Tag it and push the tag:

   ```sh
   git tag -a v0.6.0 -m "nmax 0.6.0"
   git push origin v0.6.0
   ```

3. **Approve:** GitHub → Actions → the `Release` run for `v0.6.0` → **Review deployments** → tick `release` →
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
3. **The GitHub release exists:** `gh release view v0.6.0 --repo techycorp/nullius-maximus`.
4. **First release only, retire the placeholders.** Log in as in step 1, with a crates.io token scoped `yank`, then:

   ```sh
   for c in nmax-core nmax-html nmax-fetch nmax-source nmax-macros nmax nullius-maximus; do cargo yank --registry crates-io --version 0.0.0 "$c"; done
   for p in nmax-darwin-arm64 nmax-linux-arm64-gnu nmax-linux-x64-gnu nmax; do npm deprecate --registry https://registry.npmjs.org/ "@techycorp/$p@0.0.0" "placeholder; use 0.6.0 or later"; done
   cargo logout --registry crates-io
   npm logout --registry https://registry.npmjs.org/
   ```

   Revoke the tokens as in step 1.
5. **First release only, lock npm to trusted publishing:** for each of the four packages, Settings → Publishing access
   → "Require two-factor authentication and disallow tokens" → Update Package Settings.

## Recovery

- **A failed job:** re-run it with **Re-run failed jobs**.
  - A publish job re-run needs the `release` approval again.
  - Artifacts already published are skipped.
- **`publish-rubygems` fails at its credential step:** the pending publisher has likely expired or was made under the
  wrong account. Create it again (step 4), then re-run the job.
- **`publish-npm`'s Publish step fails to authenticate** (npm exchanges the OIDC token inside `npm publish`; there is
  no separate credential step): check whether the package's trusted publisher has expired (step 3).
  If it has, delete it, create it again, then re-run the job.

## Sources

Each quote is from the subject's own docs or code, at a pinned commit and line:

- crates.io
  - [trusted-publishing page L74](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/svelte/src/routes/docs/trusted-publishing/+page.svelte#L74):
    "Your crate must already be published to crates.io (initial publish requires an API token)".
  - [the same page, L90-L96](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/svelte/src/routes/docs/trusted-publishing/+page.svelte#L90-L96):
    the GitHub fields "Repository owner", "Repository name", "Workflow filename", "Environment".
  - [`src/rate_limiter.rs` L27, L35, L52](https://github.com/rust-lang/crates.io/blob/bc85daf65b52117f70b289f191c8585879f0f420/src/rate_limiter.rs#L27-L52):
    `LimitedAction::PublishNew => 10 * 60`, burst `LimitedAction::PublishNew => 5`, and the message "You have
    published too many new crates in a short period of time".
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
    at `c6ca7f4`, the commit `release.yml` pins: `owner`, "The ID of the RubyGems.org account that owns the gem."
    (read at that commit through GitHub's contents API on 2026-12-12; the same lines at `7da9b77`).
- GitHub
  - [environments reference L28](https://github.com/github/docs/blob/9fb65586695730468eb620cc391d312f00094793/content/actions/reference/workflows-and-actions/deployments-and-environments.md#L28):
    "If you enable this setting, users who initiate a deployment cannot approve the deployment job, even if they are a
    required reviewer."

Assumptions, not checked against the registries' docs:
- **Names free:** every name in `release/expected.txt` was unregistered on 2026-12-12 (crates.io, npm, PyPI and
  RubyGems answered 404), and the npm org `techycorp` existed.
- **Environment settings:** the `release` environment matched step 2.2 on 2026-12-12 (observed through the API).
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
