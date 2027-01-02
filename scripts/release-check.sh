#!/usr/bin/env bash
# Checks that a release would work. It publishes nothing, tags nothing and
# pushes nothing: every registry command below is a dry run.
#
#   scripts/release-check.sh
#
# Environment:
#   RELEASE_TAG=v0.1.0          also require the tag to name the version
#   RELEASE_CHECK_UNRELEASED=1  before the changelog is cut: accept a
#                               non-empty [Unreleased] section instead of a
#                               section for the version
#   RELEASE_CHECK_FULL=1        build every packaged crate, including
#                               wenmar-open-db (the release workflow sets it)
#
# `mise run release-check` runs `mise run check` and `mise run js` first.
# scripts/release-check-test.sh tests this script; run it after changing it.
set -euo pipefail
cd "$(dirname "$0")/.."

PUBLISHED="wenmar-vin wenmar-vehicles wenmar-open-db"
export CARGO_INCREMENTAL=0
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

fail() {
  echo "release-check: $*" >&2
  exit 1
}

step() {
  printf '\n== %s\n' "$*"
}

step "One version everywhere"
version=$(sed -n '/^\[workspace\.package\]/,/^\[workspace\.dependencies\]/s/^version = "\(.*\)"$/\1/p' Cargo.toml)
[ -n "$version" ] || fail "Cargo.toml has no version under [workspace.package]"
echo "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' ||
  fail "the version is $version; a release is three numbers, such as 0.1.0"
echo "Cargo.toml: $version"

for crate in $PUBLISHED; do
  grep -Fxq "$crate = { version = \"$version\", path = \"crates/$crate\" }" Cargo.toml ||
    fail "[workspace.dependencies] in Cargo.toml does not have $crate at version $version"
done

node - "$version" <<'EOF' || fail "the versions disagree"
const fs = require("node:fs");
const version = process.argv[2];
const read = (path) => JSON.parse(fs.readFileSync(path, "utf8"));
const lock = read("clients/js/package-lock.json");
const found = {
  "clients/js/package.json": read("clients/js/package.json").version,
  "clients/js/package-lock.json": lock.version,
  "clients/js/package-lock.json, its root package": lock.packages[""].version,
  "crates/open-server/openapi.json, info.version": read("crates/open-server/openapi.json").info.version,
  "server.json, its version": read("server.json").version,
  // The npm fixtures record the version too, and not in a place anyone reads by
  // eye: offline-cases.json carries the server_version the decoder answers
  // with, taken from CARGO_PKG_VERSION when the crate is compiled. Distinct
  // values join into one string, so cases that disagree fail the comparison
  // rather than quietly agreeing on the first.
  "clients/js/test/fixtures/offline-cases.json, its server_version": [
    ...new Set(read("clients/js/test/fixtures/offline-cases.json").cases
      .map((c) => c.answer && c.answer.ok && c.answer.ok.server_version)
      .filter(Boolean)),
  ].join(", "),
};
let ok = true;
for (const [where, has] of Object.entries(found)) {
  console.log(`${where}: ${has}`);
  if (has !== version) {
    console.error(`release-check: ${where} has ${has}, Cargo.toml has ${version}`);
    ok = false;
  }
}
process.exit(ok ? 0 : 1);
EOF

if [ -n "${RELEASE_TAG:-}" ]; then
  [ "$RELEASE_TAG" = "v$version" ] ||
    fail "the tag is $RELEASE_TAG and the version is $version: the tag must be v$version"
  echo "tag: $RELEASE_TAG"
fi

step "The shop data package"
# wenmar-open-data-shop is published by shop-data-release.yml from
# clients/data-shop/build, which clients/data-shop/scripts/prepare.mjs writes
# from a shop file. The committed manifest's version is a placeholder that
# must never reach npm. It is checked this early because it reads two files
# and nothing else: a miss is reported before the slow steps.
node <<'EOF' || fail "the shop data package is not as a release needs it"
const fs = require("node:fs");
const refuse = (message) => {
  console.error(`release-check: ${message}`);
  process.exit(1);
};
const file = "clients/data-shop/package.json";
if (!fs.existsSync(file)) refuse(`${file} is not here`);
const manifest = JSON.parse(fs.readFileSync(file, "utf8"));
console.log(`${file}: ${manifest.name}@${manifest.version}, ships ${(manifest.files ?? []).join(", ")}`);
if (manifest.name !== "wenmar-open-data-shop") refuse(`${file} is named ${manifest.name}, not wenmar-open-data-shop`);
if (manifest.version !== "0.0.0") {
  refuse(`${file} has version ${manifest.version}; the committed version is the placeholder 0.0.0, and the real one comes from the shop file`);
}
if (!(manifest.files ?? []).includes("wenmar-open-shop.sqlite3")) {
  refuse(`${file} does not ship wenmar-open-shop.sqlite3`);
}
const prepare = fs.readFileSync("clients/data-shop/scripts/prepare.mjs", "utf8");
if (!prepare.includes("manifest.version = version;")) {
  refuse("clients/data-shop/scripts/prepare.mjs does not write the version it worked out into the package.json it publishes");
}
console.log("clients/data-shop/scripts/prepare.mjs gives the package.json it publishes its version.");
EOF

step "Every workflow's actions"
# Every workflow in this repository, not only the ones that existed when this
# check was written. release.yml publishes, data-release.yml and
# shop-data-release.yml create a release and publish, monthly-release.yml
# pushes the tag that starts release.yml, and CI runs the build a tag names. A
# tag such as v4 can be moved to other code by whoever controls the action; a
# commit cannot. A checkout that keeps its credentials leaves the job's GitHub
# token in .git/config for every later step to read, and four of these
# workflows hold a write token or ask a registry for a publishing one.
workflows=(.github/workflows/*.yml)
[ -f "${workflows[0]}" ] || fail "no workflow found under .github/workflows"
for workflow in "${workflows[@]}"; do
  node - "$workflow" <<'EOF' || fail "a workflow's actions are not pinned to commits and credential-free"
const fs = require("node:fs");
const file = process.argv[2];
const lines = fs.readFileSync(file, "utf8").split("\n");
const indent = (line) => line.length - line.trimStart().length;
let ok = true;
let count = 0;
const refuse = (index, message) => {
  console.error(`release-check: ${file}:${index + 1}: ${message}`);
  ok = false;
};
lines.forEach((line, index) => {
  const uses = line.match(/^\s*(?:- )?uses:\s*(\S+)\s*(?:#\s*(.*?)\s*)?$/);
  if (!uses) return;
  count += 1;
  const [, action, comment] = uses;
  const [name, ref] = action.split("@");
  console.log(`${action}${comment ? ` (${comment})` : ""}`);
  if (!/^[0-9a-f]{40}$/.test(ref ?? "")) {
    refuse(index, `${action} is not pinned to a commit: write ${name}@<the 40 characters of the commit> # <version>`);
  } else if (!/^v\d+\.\d+\.\d+$/.test(comment ?? "")) {
    refuse(index, `${name} is pinned to a commit with no comment saying which version it is, such as # v4.4.0`);
  }
  if (name !== "actions/checkout") return;
  // The step is the lines from its "- " to the next line indented no deeper.
  let first = index;
  while (!/^\s*- /.test(lines[first])) first -= 1;
  let last = first + 1;
  while (last < lines.length && (lines[last].trim() === "" || indent(lines[last]) > indent(lines[first]))) last += 1;
  if (!lines.slice(first, last).some((inside) => /^\s*persist-credentials:\s*false\s*$/.test(inside))) {
    refuse(index, "this checkout does not have persist-credentials: false");
  }
});
// A workflow may run no action at all. One that names an action this did not
// read has changed shape.
if (count === 0 && lines.some((line) => /^[^#]*\buses\s*:/.test(line))) refuse(0, "no action found; has the file changed shape?");
process.exit(ok ? 0 : 1);
EOF
done

step "Which crates are published"
cargo metadata --no-deps --format-version 1 --locked > "$scratch/metadata.json"
node - "$version" "$PUBLISHED" "$scratch/metadata.json" <<'EOF' || fail "the crates are not as a release needs them"
const fs = require("node:fs");
const [version, published, file] = process.argv.slice(2);
const wanted = published.split(" ").sort();
const { packages } = JSON.parse(fs.readFileSync(file, "utf8"));
let ok = true;
const publishable = [];
for (const crate of packages) {
  // `publish = false` is an empty list here; no `publish` key is null.
  const publishes = crate.publish === null;
  console.log(`${crate.name} ${crate.version} ${publishes ? "published" : "publish = false"}`);
  if (publishes) publishable.push(crate.name);
  if (crate.version !== version) {
    console.error(`release-check: ${crate.name} is ${crate.version}, the workspace is ${version}`);
    ok = false;
  }
  if (!publishes) continue;
  for (const field of ["description", "license", "repository", "readme"]) {
    if (!crate[field]) {
      console.error(`release-check: ${crate.name} has no ${field}`);
      ok = false;
    }
  }
  for (const dependency of crate.dependencies) {
    // A dependency with a path is one of this workspace's crates. A
    // published crate may depend only on published ones, except in tests.
    if (dependency.path && dependency.kind !== "dev" && !wanted.includes(dependency.name)) {
      console.error(`release-check: ${crate.name} depends on ${dependency.name}, which is not published`);
      ok = false;
    }
  }
}
if (JSON.stringify(publishable.sort()) !== JSON.stringify(wanted)) {
  console.error(
    `release-check: the crates without publish = false are ${publishable.join(", ")}; expected ${wanted.join(", ")}`,
  );
  ok = false;
}
process.exit(ok ? 0 : 1);
EOF

step "wenmar-vin without sqlite depends on serde and thiserror only"
direct=$(cargo tree --locked -p wenmar-vin -e normal --depth 1 --prefix none |
  sed '1d' | cut -d' ' -f1 | sort -u | tr '\n' ' ')
echo "wenmar-vin: $direct"
[ "$direct" = "serde thiserror " ] || fail "wenmar-vin's dependencies are: $direct"

step "The changelog"
if [ "${RELEASE_CHECK_UNRELEASED:-0}" = "1" ]; then
  awk '/^## \[Unreleased\]/{inside=1; next} /^## \[/{inside=0} inside && /^- /{found=1} END{exit !found}' CHANGELOG.md ||
    fail "CHANGELOG.md has nothing under [Unreleased]"
  echo "[Unreleased] has entries. At release they move under: ## [$version] - $(date +%Y-%m-%d)"
else
  grep -Eq "^## \[$version\] - [0-9]{4}-[0-9]{2}-[0-9]{2}$" CHANGELOG.md ||
    fail "CHANGELOG.md has no section '## [$version] - YYYY-MM-DD'. See docs/releasing.md."
  grep -E "^## \[$version\]" CHANGELOG.md
fi

step "What each crate's package holds"
for crate in $PUBLISHED; do
  echo "-- $crate"
  cargo package --list --locked --allow-dirty -p "$crate"
done

# --allow-dirty: docs/releasing.md runs this check before the release's
# changes are committed, and without the flag cargo refuses a Cargo.toml that
# differs from the last commit. A real `cargo publish` never has the flag.
step "cargo publish --dry-run"
if [ "${RELEASE_CHECK_FULL:-0}" = "1" ]; then
  cargo publish --dry-run --locked --allow-dirty -p wenmar-vin -p wenmar-vehicles -p wenmar-open-db
else
  # The two small crates are built from their packages. wenmar-open-db is
  # packaged and its dependencies resolved, but it is not built: building it
  # from its package compiles its bundled SQLite a second time.
  cargo publish --dry-run --locked --allow-dirty -p wenmar-vin -p wenmar-vehicles
  cargo publish --dry-run --locked --allow-dirty --no-verify -p wenmar-vin -p wenmar-vehicles -p wenmar-open-db
  echo "wenmar-open-db was packaged but not built from its package."
  echo "RELEASE_CHECK_FULL=1 builds it; the release workflow does."
fi

step "npm pack --dry-run"
(
  cd clients/js
  [ -d node_modules ] || npm ci --no-audit --no-fund
  # prepack is "npm run build", which now prints a line of its own to stdout
  # and would end up inside the JSON. Build to stderr, then pack without it.
  npm run build >&2
  npm pack --dry-run --json --ignore-scripts > "$scratch/pack.json"
)
node - "$version" "$scratch/pack.json" <<'EOF' || fail "the npm package is not as a release needs it"
const fs = require("node:fs");
const [version, file] = process.argv.slice(2);
const [packed] = JSON.parse(fs.readFileSync(file, "utf8"));
const allowed =
  /^(package\.json|README\.md|LICENSE|dist\/[a-z]+\.(js|d\.ts)|dist\/offline\/[a-z-]+\.(js|d\.ts)|dist\/offline\/wenmar_open\.wasm)$/;
let ok = packed.name === "wenmar-open" && packed.version === version;
console.log(`${packed.name}@${packed.version}: ${packed.files.length} files, ${packed.size} bytes packed`);
for (const { path } of packed.files) {
  console.log(`  ${path}`);
  if (!allowed.test(path)) {
    console.error(`release-check: the npm package would include ${path}`);
    ok = false;
  }
}
for (const needed of [
  "package.json",
  "README.md",
  "LICENSE",
  "dist/index.js",
  "dist/index.d.ts",
  "dist/offline/index.js",
  "dist/offline/node.js",
  "dist/offline/wasm-inline.js",
  "dist/offline/wenmar_open.wasm",
]) {
  if (!packed.files.some(({ path }) => path === needed)) {
    console.error(`release-check: the npm package would lack ${needed}`);
    ok = false;
  }
}
process.exit(ok ? 0 : 1);
EOF

step "The data package"
# wenmar-open-data is published from clients/data/build, which
# clients/data/scripts/prepare.mjs writes from a data file: it copies
# clients/data/package.json and gives the copy a version taken from the
# file's own meta table through npmVersion (clients/data/lib/version.mjs).
# The committed manifest's own version is a placeholder that must never
# reach npm, so without a built data package what can be checked here is
# that the wiring is in place: the manifest still ships the data file, and
# prepare.mjs still takes the version from npmVersion and writes it into
# the manifest it copies.
node <<'EOF' || fail "the data package is not as a release needs it"
const fs = require("node:fs");
const manifest = JSON.parse(fs.readFileSync("clients/data/package.json", "utf8"));
console.log(`clients/data/package.json ships: ${manifest.files.join(", ")}`);
if (!manifest.files.includes("wenmar-open.sqlite3")) {
  console.error("release-check: clients/data/package.json does not ship wenmar-open.sqlite3");
  process.exit(1);
}
const prepare = fs.readFileSync("clients/data/scripts/prepare.mjs", "utf8");
if (!prepare.includes("const version = npmVersion(meta.schema_version, meta.data_version);")) {
  console.error(
    "release-check: clients/data/scripts/prepare.mjs does not take the version from npmVersion(meta.schema_version, meta.data_version)",
  );
  process.exit(1);
}
if (!prepare.includes("manifest.version = version;")) {
  console.error(
    "release-check: clients/data/scripts/prepare.mjs does not write that version into the package.json it publishes",
  );
  process.exit(1);
}
console.log("clients/data/scripts/prepare.mjs gives the package.json it publishes its version.");
EOF

printf '\nrelease-check: version %s would release. Nothing was published, tagged or pushed.\n' "$version"
