# Releasing

A release publishes one version of everything at once:

- three crates on crates.io: `wenmar-vin`, `wenmar-vehicles`, `wenmar-open-db`;
- the npm package `wenmar-open`;
- a GitHub release `v<version>`, with that version's section of the changelog as its notes and the `wenmar-open` command-line tool built for macOS (arm64, x86_64) and Linux (x86_64, arm64).

It starts when a tag `v<version>` is pushed to a commit on `main`, and is run by `.github/workflows/release.yml`. No registry password or token is stored anywhere: crates.io and npm are each told, once, to trust that workflow in this repository.

The data file is released separately, every month, by `.github/workflows/data-release.yml`, as `data-YYYY.MM`. The same run publishes the file to npm as `wenmar-open-data`. A release of the code does not rebuild the data, and a data release does not publish code.

The shop file (recalls, and the datasets that follow) is released separately too, every Monday and after each data release, by `.github/workflows/shop-data-release.yml`, as `shop-YYYY.MM.DD`. Each release has two shop files: the offline file, which people download, and the full file, which the hosted server reads. The same run publishes the offline file to npm as `wenmar-open-data-shop`. See "The shop data release" below.

## The monthly release

There are two packages to publish and the order matters: `wenmar-open-data` has to be on npm before
`wenmar-open`, because the client names it as an optional peer of a schema version and anything older
does not satisfy that range. Two commands, each refusing on its own conditions:

```bash
bin/release-data   # the data package
bin/release        # the crates, the client and the archives
```

On the 10th of each month `data-release.yml` does the first of these unattended at 06:00, so usually
`bin/release-data` is only needed the first time, or when you want to see the package before it goes
out.

### The data package

```bash
bin/release-data
```

It finds the newest `data-YYYY.MM` release, downloads its file, checks it against the SHA256 the
release published, assembles `wenmar-open-data` with `clients/data/scripts/prepare.mjs` into
`clients/data/build`, and then **verifies the package**: it packs it, installs the tarball into a
scratch directory, and reads the data file's own meta table back out. A package carrying no data file
— which is what `0.0.1` on npm is — is refused there rather than after it is published.

It then stops and prints the `npm publish` to run. **Nothing is published for you**: an npm version
cannot be reused, so that command is yours to read first.

```bash
npm publish --access public clients/data/build
```

No `--provenance`, and there cannot be one: npm only makes a provenance statement for a publish coming
from GitHub Actions or GitLab CI, and refuses anywhere else with `Automatic provenance generation not
supported for provider: null` before publishing anything. A package published from your machine
carries no provenance statement. If you want one, use the workflow path — the `npm` job of
`data-release.yml`, which is a trusted publisher and needs no npm login.

It refuses rather than half-doing anything when the tree is not a clean `main` (the package embeds
this checkout's README, licence and notices), when there is no data release to name, when the
checksum does not match, when the file is not a Wenmar Open data file, when the packed package does
not hold the data that was asked for, or when that version is already on npm.

Pass `--data-version YYYY.MM` to build a specific month. Pass `--data-file PATH` to build from a file
you already have — one you built with `mise run data`, say — which skips the download.

It needs no stored credential: the release is public. `scripts/release-data.sh` holds the logic and
`scripts/release-data-test.sh` tests it; `bin/release-data` is the wrapper.

### The code release

On the 10th of each month, after the data release at 06:00, run this from a clean checkout of `main`:

```bash
bin/release
```

It is steps 1, 2 and 5 of "Making a release", in one command and with nothing to remember. It refuses rather than half-releasing when the tree is not `main`, when it is dirty, when `main` is not what `origin/main` has, when CI is not green for that commit, when there is no data release to name, or when the version is already tagged. An empty `[Unreleased]` is not a refusal: it stops successfully and says there is nothing to say, because a month with nothing to say is not a release.

**A CI run that is still going is waited for, not refused.** CI here builds the workspace, runs the npm
packages and makes two throwaway clones, so it runs for tens of minutes; it used to read CI once and
give up, which meant every release had to be started twice. It now polls every 30 seconds for up to 30
minutes and prints the run's URL while it waits. A push and this script can race — GitHub creates the
run a moment after the push — so a run that has not appeared yet is waited for too, for the same time.
Set `GH_TOKEN` to raise GitHub's rate limit, or `RELEASE_CI_POLL_SECONDS` and
`RELEASE_CI_TIMEOUT_SECONDS` to change the waiting. A run that goes red, or one still going after 30
minutes, refuses exactly as before.

It then leaves one commit and one tag in your checkout and prints the two pushes to run. **Nothing is pushed for you.** Read the diff, then:

```bash
git push origin main
git push origin v0.2.0
```

Pushing the tag starts `release.yml`, which is unchanged, and that is what publishes to crates.io, npm, GitHub and the binary archives.

The data version it records is the newest `data-YYYY.MM` release, so run it after the data release. Pass one by hand when the data release has not run yet: `bin/release --data-version 2026.10`.

No secret is stored and no GitHub setting has to change. You push as yourself, and the tag ruleset admits repository administrators, which is how every tag so far was pushed.

`scripts/release.sh` holds the logic and `scripts/release-test.sh` tests it; `bin/release` is the wrapper.

`.github/workflows/monthly-release.yml` does the same thing unattended on the same schedule. It is switched on. After pushing the tag it starts `release.yml` by name (`gh workflow run release.yml --ref v0.7.0`), because GitHub starts no workflow for a push made with a workflow's own token. v0.6.0 was tagged before it did so, and was never published. The tag ruleset does not restrict creation, because GitHub does not allow the built-in GitHub Actions app on a ruleset's bypass list: Actions pushes as `github-actions[bot]`, so a creation rule would refuse every unattended release. The ruleset still refuses updates and deletions to everyone but administrators, so a release tag cannot be moved or removed. See "One-time setup" below.

### Seeing what a release would do, without doing it

`scripts/release-bump.sh` does the version work on its own, and commits nothing:

```bash
git clone https://github.com/wenmar-pro/wenmar-open.git /tmp/try-release
cd /tmp/try-release
DATA_VERSION=2026.10 scripts/release-bump.sh
git diff
```

With neither `--patch` nor `--minor` it decides minor or patch from the changelog, following the rule in "Versions". Pass one of those to force it.

## The shop data release

A shop file holds the catalog ids of one data file, so it is always built against a released data file. `shop-data-release.yml` does this, on `main`, with nobody watching:

1. finds the newest `data-YYYY.MM` release and downloads its file, checking the checksum;
2. downloads every source (`open-data fetch nhtsa-recalls`, `open-data fetch tc-recalls`, and the others in its list, `nhtsa-mfr-comms` for bulletins among them);
3. builds two shop files with one run of `open-data build-shop`, named for the day, `2026.10.12`: the full file (`--out`), and the offline file (`--offline-out`), which is a copy of it without the datasets only the hosted service carries;
4. runs `open-data coverage` on the full file, which fails the run when less of a dataset matched the catalog than `data/coverage.yaml` asks;
5. writes the manifest (`scripts/shop-manifest.mjs`) and compares its datasets with the previous release's (`scripts/shop-datasets-check.mjs`): a dataset that is missing, empty, or under half its former size fails the run. Each file is compared with its own kind: the offline file with the previous offline file, and what only the full file holds with the previous full file;
6. creates the release `shop-2026.10.12` with five files: the offline file `wenmar-open-shop-2026.10.12.sqlite3.gz` and its `.sha256`, the full file `wenmar-open-shop-full-2026.10.12.sqlite3.gz` and its `.sha256`, and the manifest `wenmar-open-shop-2026.10.12.json`;
7. in a second job, assembles `wenmar-open-data-shop` from the released offline file and publishes it, unless that version is on npm already.

### The two files of a release

| | The offline file | The full file |
|---|---|---|
| Release asset | `wenmar-open-shop-2026.10.12.sqlite3.gz` | `wenmar-open-shop-full-2026.10.12.sqlite3.gz` |
| Holds | every dataset except the hosted-only ones | every dataset, bulletins among them |
| Size, measured 2026-10-12 | 119 MB, 26 MB to download | 280 MB, 66 MB to download |
| Who takes it | `wenmar-open data pull --shop`; the npm package `wenmar-open-data-shop` | `bin/shop-pull`, for the server's image |
| In the manifest | the fields `bytes`, `sha256` and `datasets` | the field `full`, with its own `bytes`, `sha256` and `datasets` |
| On a developer's machine | `data/build/shop/offline/wenmar-open-shop-2026.10.12.sqlite3` | `data/build/shop/wenmar-open-shop-2026.10.12.sqlite3` |

The offline file keeps the name the one file of a release had before there were two, and the manifest's first seven fields still describe it. So a command-line tool of any version downloads the offline file and never the full one. Which datasets are hosted-only is decided in one place, `Dataset::hosted_only` in `crates/wenmar-shopdata/src/dataset.rs`; `clients/data-shop/lib/hosted-only.mjs` repeats the list for the Node scripts, and a test fails when the two differ. `scripts/shop-manifest.mjs` refuses an offline file that holds one of them, and so does `clients/data-shop/scripts/prepare.mjs`, so neither the release nor the npm package can carry the full file under the offline name.

It runs every Monday at 09:00 UTC. It also runs whenever "Data release" finishes, because a new data file needs a shop file built against it: until that run is done, `wenmar-open data pull --shop` and `bin/shop-pull` find no shop release for the new data version and say so. A second release on one day is `2026.10.12.1`.

**When a run fails, nothing is published,** and last week's release stays the newest. `report-failure.yml` opens an issue, "Shop data release is failing", and closes it when a run works; it does the same for the other release workflows. Read the failed step:

- *Check how much matched the catalog.* The lines starting `below:` name the dataset and the share. The report above them lists the commonest unmatched names. Either add them to `data/shop/models.yaml`, or, if the drop is real and accepted, lower the figure in `data/coverage.yaml` in a commit that says why. Then run the workflow again from `main`.
- *No dataset of the previous release is missing.* A source answered with nothing, or with part of its file, or a dataset was dropped from the build. If it was dropped on purpose, run the workflow by hand with "accept_dataset_changes" ticked; the release notes then say so. Otherwise wait for the source and run it again. A line that says "the full file" is about a hosted-only dataset; any other is about the offline file. Making a dataset hosted-only takes it out of the offline file, which this step refuses until it is accepted that way.
- *Compress and describe.* `shop-manifest:` followed by "holds bulletins, which only the hosted service carries" means the offline file is not the offline file: the two paths given to `build-shop` or to `shop-manifest.mjs` were exchanged. Nothing was released.
- *Fetch every source.* A source could not be downloaded. Run it again later; nothing was released. EPA's three files are the exception: when EPA does not answer, the run uses the copies the last good release kept in the release `source-copies`, and its notes say so. It fails only when there is no copy, or the copy was fetched more than 120 days ago. Make new copies from a machine EPA answers, with the commands at the top of `scripts/shop-sources.sh`.
- *The `npm` job.* The GitHub release exists and is fine. Use "Re-run failed jobs", or run the workflow again: the `release` job finds the release and does nothing, and the `npm` job publishes the released file.

To rebuild a day's file, run the workflow by hand with `data_version` set to `2026.10.12.1`. To see what a release holds without downloading it:

```bash
gh release download shop-2026.10.12 --pattern '*.json' --output - | head -n 20
```

The scripts are tested by `node --test scripts/shop-release.test.mjs`, which `mise run js` and CI run. The same tests read the workflow file and hold it to the names above. The workflow itself can only be tried on GitHub.

`wenmar-shopdata`, the crate that reads a shop file, is not published to crates.io: its reader grows with every dataset, and nothing outside this repository reads a shop file from Rust yet. `scripts/release-check.sh` refuses a release in which it has lost `publish = false`.

## Versions

- Everything has the same version. It is written in `Cargo.toml` (under `[workspace.package]`, and in the three lines for `wenmar-vin`, `wenmar-vehicles` and `wenmar-open-db` under `[workspace.dependencies]`), in `clients/js/package.json` and in `server.json`.
- Until 1.0: a change an application has to react to is a new minor version (`0.1.3` to `0.2.0`). Anything else is a patch (`0.1.3` to `0.1.4`).
- The data file has its own version, `YYYY.MM`, or `YYYY.MM.N` for a rebuild. What ties code to data is the data file's schema version. A version of the code reads data files of one schema version; when that changes, it is a new minor version and the changelog says that older data files must be replaced.
- The npm package `wenmar-open-data` is versioned `<schema>.<YYYYMM>.<rebuild>`: data `2026.09` at schema version 3 is `3.202609.0`. `wenmar-open` names the schema version it reads as an optional peer, `"wenmar-open-data": "^3.0.0"` in `clients/js/package.json`. When the schema version changes, change that range in the same commit; `npm test` in `clients/js` fails until it matches the decoder.
- The shop file has its own version, the day it was built: `YYYY.MM.DD`, or `YYYY.MM.DD.N` for a rebuild. Its own schema version starts at `1` and changes only when an existing table changes shape; a new dataset is a new entry in its `datasets` value, not a new schema version. The npm package `wenmar-open-data-shop` is versioned `<schema>.<YYYYMMDD>.<rebuild>`: shop data `2026.10.12` at schema version 1 is `1.20261012.0`. Each version names, as a peer dependency, the one version of `wenmar-open-data` it was built against.
- A schema change needs the code released first, or on the same day. A data release built from `main` after the change is published as the new major version, which no released `wenmar-open` can read until then. People on the old schema keep the last file of that schema; nothing breaks for them, and they get no newer data until they upgrade.
- The API is additive only. Adding a field or an endpoint is a patch or a minor version, never a reason for a `/v2`.

## One-time setup

Do these once, in this order, before the first release. They are done by the owner of the registry accounts, in a browser.

### GitHub

1. The repository must be public. npm will not publish provenance for a package built in a private repository.
2. **Settings, Environments, New environment.** Name it `release`. Under "Deployment branches and tags" choose "Selected branches and tags" and add a tag rule `v*`, so only a release tag can use the environment.
3. Optional: in the same environment, add yourself under "Required reviewers". Each release then waits for your approval before each of its two publishing jobs.
4. **Settings, Rules, Rulesets, New tag ruleset.** Target tags matching `v*`. Restrict updates and deletions, with only repository administrators on the bypass list. Do **not** add "Restrict creations": `monthly-release.yml` creates the tag as `github-actions[bot]`, and GitHub refuses to add the GitHub Actions app to a repository ruleset's bypass list (`422 Actor GitHub Actions integration must be part of the ruleset source or owner organization`). A creation rule would therefore refuse every unattended release. Without it, anyone with write access can create a `v*` tag; updates and deletions stay administrator-only, so a tag, once cut, cannot be moved or removed.
5. Nothing further is needed for `bin/release`: you push as yourself, and administrators are already on the bypass list. The monthly release works as it is, with no secret stored. Tags are immutable to everyone but an administrator.

The `release` environment needs no change either way: it already admits deployment from a `v*` tag, and that tag is pushed before `release.yml` starts.

Nothing is added under "Secrets and variables".

### crates.io

A crate must exist before it can be given a trusted publisher, so the first version of each crate is published by hand. Do this part when the first release's commit is on `main`: see "The first release" below.

1. Sign in to crates.io with the GitHub account that will own the crates.
2. **Account Settings, API Tokens, New Token.** Name it `first publish`. Scopes: `publish-new` and `publish-update`. Expiry: one day.
3. On a clean checkout of `main`, at the commit that will be tagged:

   ```bash
   mise run release-check
   cargo login
   cargo publish --locked -p wenmar-vin -p wenmar-vehicles -p wenmar-open-db
   cargo logout
   ```

   `cargo login` asks for the token. The one `cargo publish` command publishes the three in dependency order.
4. For each of the three crates, open `https://crates.io/crates/<name>/settings`, find **Trusted Publishing**, and add a GitHub publisher:

   | Field | Value |
   |---|---|
   | Repository owner | `wenmar-pro` |
   | Repository name | `wenmar-open` |
   | Workflow filename | `release.yml` |
   | Environment | `release` |

5. On the same page of each crate, turn on the setting that requires trusted publishing for new versions. A leaked token can then publish nothing.
6. **Account Settings, API Tokens:** revoke `first publish`.

### A crate added later

The setup above names the three crates of the first release. A crate added to the workspace after that needs the same crates.io setup of its own, because crates.io has nothing to attach a trusted publisher to until the crate exists:

1. Publish its first version by hand, as steps 1 to 3 above, with `-p <crate>` in place of the three.
2. Add its GitHub trusted publisher and require trusted publishing, as steps 4 and 5 above.
3. Revoke the `first publish` token.

Skipping step 2 stays invisible until that crate's first automated release. The `crates` job asks for one token for the whole set, and crates.io scopes that token per crate: the crates with a trusted publisher publish, and the new one fails with

```
Caused by:
  the remote server responded with an error (status 403 Forbidden): The provided access token is not valid for crate `<crate>`
```

Nothing published before it is wrong. Add the trusted publisher, then use "Re-run failed jobs"; each step skips what is already published.

### npm

The package `wenmar-open` already exists: version `0.1.0` is published, and it holds the hosted client only. So no publish by hand is needed.
1. Sign in to npmjs.com as the package's owner. Open the package `wenmar-open`, then **Settings**, then **Trusted Publisher**, and choose **GitHub Actions**:

   | Field | Value |
   |---|---|
   | Organization or user | `wenmar-pro` |
   | Repository | `wenmar-open` |
   | Workflow filename | `release.yml` |
   | Environment name | `release` |
   | Allowed actions | tick `npm publish` |

   A trusted publisher created after 3 September 2026 may only stage a release (`npm stage publish`) unless `npm publish` is ticked. The workflow uses `npm publish`.
2. On the same Settings page, under **Publishing access**, choose **Require two-factor authentication and disallow tokens**.

npm does not check these values when they are saved. Every field is case-sensitive, and the workflow file name must include `.yml`. A mistake shows up as a failed `npm` job in the first release; correct the field and run the job again.

To approve each npm release by hand instead: leave `npm publish` unticked, change `npm publish --provenance --access public` in `release.yml` to `npm stage publish --access public`, and approve the staged version on npmjs.com with two-factor authentication after each release.

### npm, for the data package

`wenmar-open-data` is published by the data release, not by the code release, so it trusts a different workflow in a different environment.

1. **GitHub: Settings, Environments, New environment.** Name it `data-release`. Under "Deployment branches and tags" choose "Selected branches and tags" and add the branch `main`. Optional: add yourself as a required reviewer; each monthly run then waits for you before it publishes to npm.
2. **npmjs.com**, as the owner of `wenmar-open-data` (the name is held by a placeholder version, which is what a trusted publisher needs to attach to): open the package, **Settings**, **Trusted Publisher**, **GitHub Actions**:

   | Field | Value |
   |---|---|
   | Organization or user | `wenmar-pro` |
   | Repository | `wenmar-open` |
   | Workflow filename | `data-release.yml` |
   | Environment name | `data-release` |
   | Allowed actions | tick `npm publish` |

3. On the same page, under **Publishing access**, choose **Require two-factor authentication and disallow tokens**.

The first time, publish the data that is already released. Either run "Data release" from `main` with "Run workflow": the `release` job finds `data-2026.09` (or the current one) already released and does nothing, and the `npm` job downloads that release's file and publishes it. Or do it from a checkout, which also shows you the package first:

```bash
bin/release-data
npm publish --access public clients/data/build
```

The second needs you to be signed in to npm as the package's owner, and publishes without a
provenance statement, because npm will not make one outside a supported CI provider; the first does
not need a login at all, because the workflow is the trusted publisher, and does carry provenance.

The package is about 49 MB to upload and 167 MB unpacked. npm documents no size limit; the reports of refused packages begin at about 230 MB packed.

To check a data package after a run:

```bash
npm view wenmar-open-data version dist.unpackedSize
```

### npm, for the shop data package

`wenmar-open-data-shop` is published by the shop data release, so it trusts a third workflow in a third environment.

1. **GitHub: Settings, Environments, New environment.** Name it `shop-data-release`. Under "Deployment branches and tags" choose "Selected branches and tags" and add the branch `main`. Do not add a required reviewer unless you want to approve a publish every week.
2. **The name must exist on npm first.** A trusted publisher attaches to a package, and this one has never been published. Publish a placeholder once, by hand, signed in as the owner:

   ```bash
   mkdir /tmp/wenmar-open-data-shop && cd /tmp/wenmar-open-data-shop
   printf '{ "name": "wenmar-open-data-shop", "version": "0.0.1", "description": "Placeholder. The shop data arrives with the first shop data release.", "license": "MIT" }\n' > package.json
   npm publish --access public
   ```

3. **npmjs.com**, as the owner: open the package, **Settings**, **Trusted Publisher**, **GitHub Actions**:

   | Field | Value |
   |---|---|
   | Organization or user | `wenmar-pro` |
   | Repository | `wenmar-open` |
   | Workflow filename | `shop-data-release.yml` |
   | Environment name | `shop-data-release` |
   | Allowed actions | tick `npm publish` |

4. On the same page, under **Publishing access**, choose **Require two-factor authentication and disallow tokens**.
5. Run "Shop data release" from `main` with "Run workflow", and watch both jobs. The first run has no previous release to compare with, which is not a failure.

The package is about 17 MB to upload and 77 MB unpacked with recalls alone.

## Making a release

1. **Set the version**, on a branch. Replace `0.1.0` with the new version in the four lines of `Cargo.toml`, then:

   ```bash
   (cd clients/js && npm version --no-git-tag-version 0.2.0)
   cargo check --workspace
   UPDATE_OPENAPI=1 cargo test --workspace --all-features --test it openapi
   ```

   The first updates `package.json` and `package-lock.json`; the second, `Cargo.lock`; the third, the version inside `crates/open-server/openapi.json`. `server.json` at the repository root names the hosted server for the MCP registry and takes the version by hand: replace its `version` too, and the check in step 3 refuses a release where it disagrees. `wenmar-open` `0.1.0` is already on npm, with the hosted client only, and npm takes a version once: the release that carries the offline mode is `0.2.0`, so this step is not skipped for it.

2. **Cut the changelog.** In `CHANGELOG.md`, rename `## [Unreleased]` to `## [0.2.0] - 2026-11-03` (the version and today's date) and add a new, empty `## [Unreleased]` above it.

3. **Check.**

   ```bash
   mise run release-check
   ```

   It runs the tests, checks that every version agrees and that the changelog has the section, checks that every action in `release.yml` is pinned to a commit, and runs `cargo publish --dry-run` and `npm pack --dry-run`. It publishes nothing. It is run before the commit, on the changes of steps 1 and 2 as they are in the working tree. Commit when it passes.

4. **Merge the branch into `main`** in the usual way, and wait for CI on `main`.

5. **Tag `main` and push the tag.**

   ```bash
   git switch main
   git pull
   git tag v0.2.0
   git push origin v0.2.0
   ```

6. **Watch the run** under Actions, "Release". If the `release` environment has a required reviewer, approve the `crates` job and then the `npm` job.

7. **Look at the result.**

   ```bash
   npm view wenmar-open version
   cargo search wenmar-vin
   ```

   The npm page shows a provenance statement naming this repository and the workflow. The GitHub release's notes are the changelog's section, and it has four archives and SHA256SUMS.

## The first release

`wenmar-open` `0.1.0` is published on npm, and it holds the hosted client only. The first release that carries the offline mode is `0.2.0`, and it is made by the steps of "Making a release" above.

The first release differs in one way: the crates are published by hand, because crates.io has nothing to attach a trusted publisher to until they exist. In order:

1. Do the GitHub and npm parts of the one-time setup.
2. Do steps 2 to 4 of "Making a release": cut the changelog for `0.1.0`, run `mise run release-check`, merge to `main`.
3. Do the crates.io part of the one-time setup, from that commit on `main`.
4. Do steps 5 to 7: tag `v0.1.0` and push the tag. The `crates` job finds all three crates on crates.io and publishes nothing, and the release is created.

## The binaries

The release has one archive per platform, `wenmar-open-<target>.tar.gz`, each holding the single file `wenmar-open`, and `SHA256SUMS`.

| Target | Runs on |
|---|---|
| `aarch64-apple-darwin` | macOS on Apple silicon |
| `x86_64-apple-darwin` | macOS on Intel |
| `x86_64-unknown-linux-gnu` | Linux on x86_64, glibc 2.35 or later |
| `aarch64-unknown-linux-gnu` | Linux on arm64, glibc 2.35 or later |

After a release, check one by hand:

```bash
curl -fsSL -o wenmar-open.tar.gz https://github.com/wenmar-pro/wenmar-open/releases/latest/download/wenmar-open-aarch64-apple-darwin.tar.gz
curl -fsSL https://github.com/wenmar-pro/wenmar-open/releases/latest/download/SHA256SUMS | grep aarch64-apple-darwin
shasum -a 256 wenmar-open.tar.gz
tar -xzf wenmar-open.tar.gz
./wenmar-open --version
```

The two checksums must be the same, and the version must be the one released. The macOS binaries are not signed or notarized: one downloaded with a browser is stopped by Gatekeeper until it is allowed in System Settings, and one downloaded with `curl` is not.

If a `binaries` job fails, the version is already published and the release exists. Use "Re-run failed jobs"; the archive is attached when the job passes, and `checksums` runs after all four.

## If a release fails

- **`verify` failed.** Nothing was published. Fix the cause, merge it into `main`, delete the tag (`git push origin :refs/tags/v0.2.0`, then `git tag -d v0.2.0`) and tag the new commit. Deleting a tag is safe only while nothing has been published for it.
- **A later job failed.** Something may be published. Do not delete the tag. Fix what is outside the repository (a registry setting, an outage) and use "Re-run failed jobs". Each step skips what is already published.
- **The `crates` job failed with `403 Forbidden: The provided access token is not valid for crate ...`.** That crate has no trusted publisher, or its repository, workflow or environment does not match. Fix it at `https://crates.io/crates/<name>/settings`; see "A crate added later".
- **The data release's `npm` job failed.** The GitHub release exists and is fine. Fix the cause and use "Re-run failed jobs", or run the workflow again from `main`: the `release` job finds the release and does nothing, and the `npm` job publishes the released file. A data package that is wrong cannot be replaced: publish a rebuild (`data_version` `2026.09.1` in "Run workflow", which becomes `3.202609.1`) and `npm deprecate wenmar-open-data@3.202609.0 "use 3.202609.1"`.
- **The shop data release failed.** See "The shop data release": nothing is published by a failed `release` job, and a failed `npm` job is run again. A shop data package that is wrong cannot be replaced: publish a rebuild (`data_version` `2026.10.12.1` in "Run workflow", which becomes `1.20261012.1`) and `npm deprecate wenmar-open-data-shop@1.20261012.0 "use 1.20261012.1"`.
- **A published version is wrong.** A version on crates.io or npm cannot be replaced. Release a new patch version, then mark the bad one: `cargo yank --version 0.2.0 wenmar-vin` (and the other two crates), and `npm deprecate wenmar-open@0.2.0 "use 0.2.1"`. Both need you to be signed in.

## What a release does not do

- It does not deploy `open.wenmarpro.com`. That is `docs/deploy.md`.
- It does not build or publish a data file or `wenmar-open-data`. The data release does.
- It does not build or publish a shop file or `wenmar-open-data-shop`, and it does not change `SHOP_VERSION` in `config/deploy.yml`. The shop data release does the first; `bin/shop-pull` does the second, before a deploy.
- It does not deploy. The release writes the data version into `config/deploy.yml` and commits it to `main`; `kamal deploy` stays a command a person runs.
