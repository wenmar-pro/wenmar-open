// The scripts of a shop data release: the manifest, the check that no
// dataset went missing, and the fetch of the release that pairs with a data
// file. No network: shop-pull reads a directory instead.
//
//   node --test scripts/shop-release.test.mjs
//
// The manifest needs node:sqlite, Node 22.16 or later. On an older Node the
// tests that build a shop file are skipped.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const sqlite = await import("node:sqlite").catch(() => undefined);
const skip = sqlite === undefined ? "needs node:sqlite of Node 22.16 or later" : false;

const scripts = fileURLToPath(new URL("./", import.meta.url));
const directory = realpathSync(mkdtempSync(join(tmpdir(), "wenmar-open-shop-release-")));
after(() => rmSync(directory, { recursive: true, force: true }));

const US = { as_of: "2026-10-11", rows: 7, licence: "public-domain", attribution: "" };
const CA = { as_of: "2026-10-06", rows: 2, licence: "ogl-canada", attribution: "Contains information licensed under the Open Government Licence – Canada." };

function run(script, args, env = {}) {
  const done = spawnSync("node", [join(scripts, script), ...args], { encoding: "utf8", env: { ...process.env, ...env } });
  return { code: done.status, out: done.stdout, err: done.stderr };
}

/** A shop file with the given meta rows. */
function shopFile(name, meta) {
  const path = join(directory, name);
  const database = new sqlite.DatabaseSync(path);
  database.exec("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);");
  const insert = database.prepare("INSERT INTO meta (key, value) VALUES (?, ?)");
  for (const [key, value] of Object.entries(meta)) insert.run(key, value);
  database.close();
  return path;
}

const META = {
  schema_version: "1",
  data_version: "2026.10.12",
  catalog_data_version: "2026.09",
  built_at: "2026-10-12 06:00:00",
  datasets: JSON.stringify({ recalls_us: US, recalls_ca: CA }),
};

function manifestFile(name, manifest) {
  const path = join(directory, name);
  writeFileSync(path, JSON.stringify(manifest));
  return path;
}

test("the manifest is read from the file's own meta table", { skip }, () => {
  const shop = shopFile("named-anything.sqlite3", META);
  const packed = join(directory, "named-anything.sqlite3.gz");
  writeFileSync(packed, gzipSync(readFileSync(shop)));
  const { code, out, err } = run("shop-manifest.mjs", [shop, packed]);
  assert.equal(code, 0, err);
  assert.deepEqual(JSON.parse(out), {
    data_version: "2026.10.12",
    catalog_data_version: "2026.09",
    schema_version: "1",
    built_at: "2026-10-12 06:00:00",
    bytes: readFileSync(shop).length,
    sha256: createHash("sha256").update(readFileSync(packed)).digest("hex"),
    datasets: { recalls_us: US, recalls_ca: CA },
  });
  // The keys come in this order, and the text ends with one newline.
  assert.deepEqual(Object.keys(JSON.parse(out)), [
    "data_version",
    "catalog_data_version",
    "schema_version",
    "built_at",
    "bytes",
    "sha256",
    "datasets",
  ]);
  assert.ok(out.endsWith("}\n"));
});

test("the manifest refuses what is not a shop file", { skip }, () => {
  const packed = join(directory, "any.gz");
  writeFileSync(packed, gzipSync("x"));
  const cases = [
    [shopFile("no-catalog.sqlite3", { ...META, catalog_data_version: "" }), "its meta table has no catalog_data_version"],
    [shopFile("monthly.sqlite3", { ...META, data_version: "2026.10" }), "which is not like 2026.10.12"],
    [shopFile("bad-datasets.sqlite3", { ...META, datasets: "[]" }), "datasets value that is not an object"],
    [shopFile("not-json.sqlite3", { ...META, datasets: "{" }), "datasets value that is not JSON"],
  ];
  for (const [shop, message] of cases) {
    const { code, out, err } = run("shop-manifest.mjs", [shop, packed]);
    assert.equal(code, 1, shop);
    assert.equal(out, "", shop);
    assert.ok(err.includes(message), err);
  }
  const text = join(directory, "text.sqlite3");
  writeFileSync(text, "this is not a database");
  assert.equal(run("shop-manifest.mjs", [text, packed]).code, 1);
  assert.equal(run("shop-manifest.mjs", [cases[0][0], join(directory, "absent.gz")]).code, 1);
  assert.equal(run("shop-manifest.mjs", []).code, 2);
});

test("a release that holds everything the one before held is accepted", () => {
  const before = manifestFile("before.json", { data_version: "2026.10.05", datasets: { recalls_us: US, recalls_ca: CA } });
  const grown = manifestFile("grown.json", {
    data_version: "2026.10.12",
    datasets: { recalls_us: { ...US, rows: 9 }, recalls_ca: CA, bulletins: { ...US, rows: 4 } },
  });
  const { code, out, err } = run("shop-datasets-check.mjs", [grown, before]);
  assert.equal(code, 0, err);
  assert.ok(out.includes("recalls_us: 9 rows, as of 2026-10-11 (was 7)"), out);
  assert.ok(out.includes("bulletins: 4 rows, as of 2026-10-11 (new)"), out);
  assert.ok(out.includes("2026.10.12 holds everything 2026.10.05 held."), out);
  // The first release has nothing to be compared with.
  const first = run("shop-datasets-check.mjs", [grown]);
  assert.equal(first.code, 0, first.err);
  assert.ok(first.out.includes("holds everything none held."), first.out);
});

test("a release that lost a dataset, emptied one or halved one is refused, by name", () => {
  const before = manifestFile("had.json", { data_version: "2026.10.05", datasets: { recalls_us: US, recalls_ca: CA } });
  const cases = [
    [{ recalls_us: US }, ["recalls_ca was in 2026.10.05 and is missing from 2026.10.12"]],
    [{}, ["recalls_ca was in", "recalls_us was in"]],
    [{ recalls_us: US, recalls_ca: { ...CA, rows: 0 } }, ["recalls_ca has no rows in 2026.10.12"]],
    [{ recalls_us: { ...US, rows: 3 }, recalls_ca: CA }, ["recalls_us has 3 rows in 2026.10.12 and had 7 in 2026.10.05: fewer than half"]],
  ];
  cases.forEach(([datasets, messages], index) => {
    const lost = manifestFile(`lost-${index}.json`, { data_version: "2026.10.12", datasets });
    const { code, err } = run("shop-datasets-check.mjs", [lost, before]);
    assert.equal(code, 1, err);
    for (const message of messages) assert.ok(err.includes(message), err);
    assert.ok(err.includes("not released"), err);
  });
  // A new dataset with no rows is refused even on the first release.
  const empty = manifestFile("empty.json", { data_version: "2026.10.12", datasets: { recalls_us: { ...US, rows: 0 } } });
  assert.equal(run("shop-datasets-check.mjs", [empty]).code, 1);
  // Exactly half is not fewer than half.
  const half = manifestFile("half.json", { data_version: "2026.10.12", datasets: { recalls_us: { ...US, rows: 4 }, recalls_ca: { ...CA, rows: 1 } } });
  assert.equal(run("shop-datasets-check.mjs", [half, before]).code, 0);
});

test("what is not a manifest is a usage error, not a refusal", () => {
  const good = manifestFile("good.json", { data_version: "2026.10.12", datasets: { recalls_us: US } });
  const list = manifestFile("list.json", []);
  const text = join(directory, "text.json");
  writeFileSync(text, "not json");
  assert.equal(run("shop-datasets-check.mjs", []).code, 2);
  assert.equal(run("shop-datasets-check.mjs", [list]).code, 2);
  assert.equal(run("shop-datasets-check.mjs", [good, text]).code, 2);
  assert.equal(run("shop-datasets-check.mjs", [join(directory, "absent.json")]).code, 2);
});

// ----- shop-pull -----

const DEPLOY = `service: wenmar-open
env:
  clear:
    OPEN_DATA: /app/data/wenmar-open.sqlite3
    OPEN_SHOP_DATA: /app/data/wenmar-open-shop.sqlite3
builder:
  args:
    # The data release baked into the image.
    DATA_VERSION: "2026.09"
    # The shop data release baked into the image.
    SHOP_VERSION: "2026.10.05"
`;

/** A checkout with a deploy file, and a directory standing in for GitHub. */
function world(name, releases) {
  const root = join(directory, name);
  const served = join(root, "served");
  mkdirSync(join(root, "config"), { recursive: true });
  mkdirSync(served, { recursive: true });
  writeFileSync(join(root, "config/deploy.yml"), DEPLOY);
  const list = [];
  for (const { version, catalog, draft = false, files = ["gz", "json", "sha256"], corrupt = false, full = false, fullAsset = true, corruptFull = false } of releases) {
    const base = `wenmar-open-shop-${version}`;
    const unpacked = Buffer.from(`shop file ${version} for ${catalog}`);
    const packed = gzipSync(unpacked);
    const manifest = {
      data_version: version,
      catalog_data_version: catalog,
      schema_version: "1",
      built_at: "2026-10-12 06:00:00",
      bytes: unpacked.length,
      sha256: createHash("sha256").update(packed).digest("hex"),
      datasets: { recalls_us: US },
    };
    // A release with two files: the full one has a name of its own, and
    // the manifest's `full` describes it.
    const fullName = `wenmar-open-shop-full-${version}.sqlite3.gz`;
    if (full) {
      const whole = Buffer.from(`full shop file ${version} for ${catalog}`);
      const wholePacked = gzipSync(whole);
      manifest.full = {
        bytes: whole.length,
        sha256: createHash("sha256").update(wholePacked).digest("hex"),
        datasets: { recalls_us: US, bulletins: { as_of: "2026-10-11", rows: 5, licence: "public-domain", attribution: "" } },
      };
      writeFileSync(join(served, fullName), corruptFull ? gzipSync("something else") : wholePacked);
    }
    writeFileSync(join(served, `${base}.sqlite3.gz`), corrupt ? gzipSync("something else") : packed);
    writeFileSync(join(served, `${base}.json`), JSON.stringify(manifest));
    const names = { gz: `${base}.sqlite3.gz`, json: `${base}.json`, sha256: `${base}.sqlite3.gz.sha256`, full: fullName };
    const listed = full && fullAsset ? ["full", ...files] : files;
    list.push({
      tag_name: `shop-${version}`,
      draft,
      prerelease: false,
      assets: listed.map((kind) => ({ name: names[kind], browser_download_url: `https://example.invalid/${names[kind]}` })),
    });
  }
  // Releases of other kinds are in the same list.
  list.push({ tag_name: "data-2026.09", draft: false, prerelease: false, assets: [] });
  list.push({ tag_name: "v0.2.0", draft: false, prerelease: false, assets: [] });
  writeFileSync(join(served, "releases.json"), JSON.stringify(list));
  const pull = (...args) => run("shop-pull.mjs", ["--root", root, ...args], { SHOP_PULL_DIR: served });
  const shopVersion = () => /SHOP_VERSION: "(.*)"/.exec(readFileSync(join(root, "config/deploy.yml"), "utf8"))[1];
  return { root, pull, shopVersion };
}

test("shop-pull takes the newest release that pairs with the data version of the deploy file", () => {
  const { root, pull, shopVersion } = world("pairs", [
    { version: "2026.10.05", catalog: "2026.09" },
    { version: "2026.10.12", catalog: "2026.09" },
    { version: "2026.10.12.1", catalog: "2026.10" },
    { version: "2026.10.19", catalog: "2026.10", draft: true },
    { version: "2026.10.26", catalog: "2026.09", files: ["gz", "sha256"] },
  ]);
  const { code, out, err } = pull();
  assert.equal(code, 0, err);
  const path = join(root, "data/build/shop/wenmar-open-shop-2026.10.12.sqlite3");
  assert.equal(readFileSync(path, "utf8"), "shop file 2026.10.12 for 2026.09");
  assert.ok(!existsSync(`${path}.part`));
  assert.equal(shopVersion(), "2026.10.12");
  assert.ok(out.includes("shop-2026.10.12.1 pairs with data 2026.10"), out);
  assert.ok(out.includes("SHOP_VERSION 2026.10.05 -> 2026.10.12"), out);
  // Nothing else in the deploy file moved.
  assert.equal(readFileSync(join(root, "config/deploy.yml"), "utf8"), DEPLOY.replace('"2026.10.05"', '"2026.10.12"'));
  // A second run downloads nothing and changes nothing.
  const again = pull();
  assert.equal(again.code, 0, again.err);
  assert.ok(again.out.includes("is already here"), again.out);
  assert.ok(again.out.includes("already names SHOP_VERSION 2026.10.12"), again.out);
  // Another data version is paired on request.
  const other = pull("--data-version", "2026.10");
  assert.equal(other.code, 0, other.err);
  assert.equal(shopVersion(), "2026.10.12.1");
});

test("shop-pull changes nothing when no release pairs, or when the download is not the release's file", () => {
  const none = world("none", [{ version: "2026.10.12", catalog: "2026.08" }]);
  const refused = none.pull();
  assert.equal(refused.code, 1);
  assert.ok(refused.err.includes("pairs with data 2026.09"), refused.err);
  assert.ok(refused.err.includes("Shop data release"), refused.err);
  assert.equal(none.shopVersion(), "2026.10.05");
  assert.ok(!existsSync(join(none.root, "data/build/shop")));

  const empty = world("empty", []);
  const nothing = empty.pull();
  assert.equal(nothing.code, 1);
  assert.ok(nothing.err.includes("no shop data release has been published yet"), nothing.err);

  const bad = world("bad", [{ version: "2026.10.12", catalog: "2026.09", corrupt: true }]);
  const wrong = bad.pull();
  assert.equal(wrong.code, 1);
  assert.ok(wrong.err.includes("its manifest says"), wrong.err);
  assert.equal(bad.shopVersion(), "2026.10.05");
  assert.ok(!existsSync(join(bad.root, "data/build/shop/wenmar-open-shop-2026.10.12.sqlite3")));

  assert.equal(none.pull("--data-version", "soon").code, 1);
});

// ----- two files: the offline one and the full one -----

const BULLETINS = { as_of: "2026-10-11", rows: 5, licence: "public-domain", attribution: "" };
const OFFLINE = { recalls_us: US, recalls_ca: CA };
const FULL_META = { ...META, datasets: JSON.stringify({ ...OFFLINE, bulletins: BULLETINS }) };

test("the manifest of two files describes the offline one as before and adds the full one", { skip }, () => {
  const offline = shopFile("two-offline.sqlite3", META);
  const full = shopFile("two-full.sqlite3", FULL_META);
  const [packed, fullPacked] = [join(directory, "two-offline.gz"), join(directory, "two-full.gz")];
  writeFileSync(packed, gzipSync(readFileSync(offline)));
  writeFileSync(fullPacked, gzipSync(readFileSync(full)));
  const { code, out, err } = run("shop-manifest.mjs", [offline, packed, full, fullPacked]);
  assert.equal(code, 0, err);
  const manifest = JSON.parse(out);
  // `full` is the eighth and last field.
  assert.deepEqual(Object.keys(manifest), [
    "data_version",
    "catalog_data_version",
    "schema_version",
    "built_at",
    "bytes",
    "sha256",
    "datasets",
    "full",
  ]);
  assert.deepEqual(manifest.full, {
    bytes: readFileSync(full).length,
    sha256: createHash("sha256").update(readFileSync(fullPacked)).digest("hex"),
    datasets: { ...OFFLINE, bulletins: BULLETINS },
  });
  // The first seven are what the offline file alone gives: an older
  // command-line tool reads the same manifest it always did.
  const alone = JSON.parse(run("shop-manifest.mjs", [offline, packed]).out);
  const { full: added, ...first } = manifest;
  assert.deepEqual(first, alone);
  assert.deepEqual(manifest.datasets, OFFLINE);
  assert.ok(added !== undefined);
});

test("the manifest refuses a full file given as the offline one, and two files that are not one build", { skip }, () => {
  const packed = join(directory, "pair.gz");
  writeFileSync(packed, gzipSync("x"));
  const offline = shopFile("pair-offline.sqlite3", META);
  const full = shopFile("pair-full.sqlite3", FULL_META);
  const withDatasets = (name, datasets, more = {}) => shopFile(name, { ...META, ...more, datasets: JSON.stringify(datasets) });
  const cases = [
    [[full, packed], "holds bulletins, which only the hosted service carries"],
    [[full, packed, full, packed], "holds bulletins, which only the hosted service carries"],
    [[offline, packed, withDatasets("pair-day.sqlite3", { ...OFFLINE, bulletins: BULLETINS }, { data_version: "2026.10.13" }), packed], "has data_version 2026.10.13"],
    [[offline, packed, withDatasets("pair-catalog.sqlite3", { ...OFFLINE, bulletins: BULLETINS }, { catalog_data_version: "2026.08" }), packed], "has catalog_data_version 2026.08"],
    [[offline, packed, withDatasets("pair-rows.sqlite3", { recalls_us: { ...US, rows: 9 }, recalls_ca: CA, bulletins: BULLETINS }), packed], "recalls_us has 7 rows in"],
    [[offline, packed, withDatasets("pair-lacks.sqlite3", { recalls_us: US, bulletins: BULLETINS }), packed], "recalls_ca has 2 rows in"],
    [[withDatasets("pair-short.sqlite3", { recalls_us: US }), packed, full, packed], "holds recalls_ca, which"],
  ];
  for (const [args, message] of cases) {
    const { code, out, err } = run("shop-manifest.mjs", args);
    assert.equal(code, 1, message);
    assert.equal(out, "", message);
    assert.ok(err.includes(message), err);
  }
  // One file of a pair without the other is wrong usage.
  assert.equal(run("shop-manifest.mjs", [offline, packed, full]).code, 2);
  assert.equal(run("shop-manifest.mjs", [offline]).code, 2);
});

test("each file of a release is compared with its own kind", () => {
  const two = (name, version, datasets, hosted) =>
    manifestFile(name, { data_version: version, datasets, full: { bytes: 1, sha256: "", datasets: { ...datasets, ...hosted } } });
  const check = (...args) => run("shop-datasets-check.mjs", args);
  const one = manifestFile("kind-one.json", { data_version: "2026.10.05", datasets: OFFLINE });

  // The first release with a full file: what the full file adds is new.
  const first = two("kind-first.json", "2026.10.12", OFFLINE, { bulletins: BULLETINS });
  const started = check(first, one);
  assert.equal(started.code, 0, started.err);
  assert.ok(started.out.includes("recalls_us: 7 rows, as of 2026-10-11 (was 7)\n"), started.out);
  assert.ok(started.out.includes("bulletins: 5 rows, as of 2026-10-11 (new), full file only"), started.out);
  assert.ok(started.out.includes("2026.10.12 holds everything 2026.10.05 held."), started.out);
  assert.equal(check(first).code, 0);

  // The next one: the full file's own datasets against the previous full file.
  const next = two("kind-next.json", "2026.10.19", OFFLINE, { bulletins: { ...BULLETINS, rows: 6 } });
  const grown = check(next, first);
  assert.equal(grown.code, 0, grown.err);
  assert.ok(grown.out.includes("bulletins: 6 rows, as of 2026-10-11 (was 5), full file only"), grown.out);

  const refusals = [
    // The full file lost its dataset, or there is no full file any more.
    [two("kind-lost.json", "2026.10.19", OFFLINE, {}), "bulletins was in the full file of 2026.10.12 and is missing from the full file of 2026.10.19"],
    [manifestFile("kind-single.json", { data_version: "2026.10.19", datasets: OFFLINE }), "bulletins was in the full file of 2026.10.12 and is missing from the full file of 2026.10.19"],
    [two("kind-halved.json", "2026.10.19", OFFLINE, { bulletins: { ...BULLETINS, rows: 2 } }), "bulletins has 2 rows in the full file of 2026.10.19 and had 5 in 2026.10.12: fewer than half"],
    [two("kind-empty.json", "2026.10.19", OFFLINE, { bulletins: { ...BULLETINS, rows: 0 } }), "bulletins has no rows in the full file of 2026.10.19"],
    // The offline file lost a dataset. That the full file still has it does not help the people who download.
    [two("kind-moved.json", "2026.10.19", { recalls_us: US }, { recalls_ca: CA, bulletins: BULLETINS }), "recalls_ca was in 2026.10.12 and is missing from 2026.10.19"],
  ];
  for (const [manifest, message] of refusals) {
    const { code, err } = check(manifest, first);
    assert.equal(code, 1, message);
    assert.ok(err.includes(message), err);
    assert.ok(err.includes("not released"), err);
  }

  // A release from before there were two files, whose one file held
  // bulletins: they are in the full file now, and are not lost.
  const mixed = manifestFile("kind-mixed.json", { data_version: "2026.10.05", datasets: { ...OFFLINE, bulletins: BULLETINS } });
  const kept = check(first, mixed);
  assert.equal(kept.code, 0, kept.err);
  assert.ok(kept.out.includes("bulletins: 5 rows, as of 2026-10-11 (was 5), full file only"), kept.out);

  // A full that is not an object with datasets is not a manifest.
  const broken = manifestFile("kind-broken.json", { data_version: "2026.10.19", datasets: OFFLINE, full: { bytes: 1 } });
  assert.equal(check(broken).code, 2);
  assert.equal(check(first, broken).code, 2);
});

test("shop-pull takes the full file of a release that has one, under the name the image copies", () => {
  const { root, pull, shopVersion } = world("full", [
    { version: "2026.10.05", catalog: "2026.09" },
    { version: "2026.10.12", catalog: "2026.09", full: true },
  ]);
  const { code, out, err } = pull();
  assert.equal(code, 0, err);
  const shop = join(root, "data/build/shop");
  const path = join(shop, "wenmar-open-shop-2026.10.12.sqlite3");
  assert.equal(readFileSync(path, "utf8"), "full shop file 2026.10.12 for 2026.09");
  // One file, where the Dockerfile and `mise run serve` look for it: no
  // second name and no offline directory.
  assert.deepEqual(readdirSync(shop), ["wenmar-open-shop-2026.10.12.sqlite3"]);
  assert.equal(shopVersion(), "2026.10.12");
  assert.ok(out.includes("taking the full file, wenmar-open-shop-full-2026.10.12.sqlite3.gz"), out);
  assert.equal(readFileSync(join(root, "config/deploy.yml"), "utf8"), DEPLOY.replace('"2026.10.05"', '"2026.10.12"'));
  // A second run downloads nothing.
  const again = pull();
  assert.equal(again.code, 0, again.err);
  assert.ok(again.out.includes("is already here"), again.out);
  // The offline file left under that name is not taken for the full one.
  writeFileSync(path, "shop file 2026.10.12 for 2026.09");
  const replaced = pull();
  assert.equal(replaced.code, 0, replaced.err);
  assert.equal(readFileSync(path, "utf8"), "full shop file 2026.10.12 for 2026.09");

  // A release from before there were two files: its one file is taken.
  const older = world("one-file", [{ version: "2026.10.05", catalog: "2026.09" }]);
  const whole = older.pull();
  assert.equal(whole.code, 0, whole.err);
  assert.ok(whole.out.includes("shop-2026.10.05 has one file"), whole.out);
  assert.equal(readFileSync(join(older.root, "data/build/shop/wenmar-open-shop-2026.10.05.sqlite3"), "utf8"), "shop file 2026.10.05 for 2026.09");
});

test("shop-pull never takes the offline file in place of a full file that is missing or wrong", () => {
  const missing = world("full-missing", [{ version: "2026.10.12", catalog: "2026.09", full: true, fullAsset: false }]);
  const absent = missing.pull();
  assert.equal(absent.code, 1);
  assert.ok(absent.err.includes("the release has no wenmar-open-shop-full-2026.10.12.sqlite3.gz"), absent.err);
  assert.equal(missing.shopVersion(), "2026.10.05");
  assert.ok(!existsSync(join(missing.root, "data/build/shop")));

  const bad = world("full-bad", [{ version: "2026.10.12", catalog: "2026.09", full: true, corruptFull: true }]);
  const wrong = bad.pull();
  assert.equal(wrong.code, 1);
  assert.ok(wrong.err.includes("its manifest says"), wrong.err);
  assert.equal(bad.shopVersion(), "2026.10.05");
  assert.ok(!existsSync(join(bad.root, "data/build/shop/wenmar-open-shop-2026.10.12.sqlite3")));
});

// ----- the workflow file -----

test("the release workflow builds two files and publishes each under its own name", () => {
  const workflow = readFileSync(join(scripts, "../.github/workflows/shop-data-release.yml"), "utf8");
  const has = (text, within = workflow) => assert.ok(within.includes(text), `the workflow has no: ${text}`);
  // Bulletins are fetched and built, and the offline copy is written.
  has("scripts/shop-sources.sh fetch");
  const sources = readFileSync(join(scripts, "shop-sources.sh"), "utf8");
  assert.match(sources, /^SOURCES="[^"\n]*\bnhtsa-mfr-comms\b[^"\n]*"$/m);
  has("--nhtsa-mfr-comms data/build/sources/nhtsa-mfr-comms");
  has('--out "data/build/shop/wenmar-open-shop-$VERSION.sqlite3"');
  has('--offline-out "data/build/shop/offline/wenmar-open-shop-$VERSION.sqlite3"');
  // Coverage is measured on the full file.
  has('--shop "data/build/shop/wenmar-open-shop-$VERSION.sqlite3"');
  assert.ok(!workflow.includes('--shop "data/build/shop/offline'));
  // The offline file keeps the published name; the full file has its own.
  has('file="wenmar-open-shop-$VERSION.sqlite3"');
  has('full="wenmar-open-shop-full-$VERSION.sqlite3"');
  has('gzip -9 -c "data/build/shop/offline/$file" > "$release/$file.gz"');
  has('gzip -9 -c "data/build/shop/$file" > "$release/$full.gz"');
  has('sha256sum "$file.gz" > "$file.gz.sha256"');
  has('sha256sum "$full.gz" > "$full.gz.sha256"');
  has('"data/build/shop/offline/$file" "$release/$file.gz" \\\n            "data/build/shop/$file" "$release/$full.gz" > "$manifest"');
  // Five files in the release.
  has('gh release create "shop-$VERSION" "$base.sqlite3.gz" "$base.sqlite3.gz.sha256" "$full.sqlite3.gz" "$full.sqlite3.gz.sha256" "$base.json"');
  // The npm job downloads by the offline name and never asks for the full file.
  const npm = workflow.slice(workflow.indexOf("\n  npm:\n"));
  assert.ok(npm.startsWith("\n  npm:\n"));
  has('shop="wenmar-open-shop-$SHOP_VERSION"', npm);
  has('--pattern "$shop.sqlite3.gz" --pattern "$shop.sqlite3.gz.sha256" --pattern "$shop.json"', npm);
  assert.ok(!/--pattern "[^"]*full/.test(npm));
  assert.ok(!npm.includes("wenmar-open-shop-full"));
});

// ----- where each file is, in this repository -----

test("nothing that picks the newest shop file reaches into data/build/shop/offline", () => {
  const top = join(scripts, "..");
  const mise = readFileSync(join(top, "mise.toml"), "utf8");
  // `mise run coverage` and `mise run serve` each pick the newest shop file.
  const picks = mise.split("\n").filter((line) => /^shop=\$\(ls data\/build\/shop\//.test(line));
  assert.ok(picks.length >= 2, picks.join("\n"));
  // The newest file of all is an offline copy, and is not the one picked.
  const root = join(directory, "picks");
  mkdirSync(join(root, "data/build/shop/offline"), { recursive: true });
  for (const name of ["wenmar-open-shop-2026.10.05.sqlite3", "wenmar-open-shop-2026.10.12.sqlite3", "offline/wenmar-open-shop-2026.10.12.sqlite3", "offline/wenmar-open-shop-2026.10.19.sqlite3"]) {
    writeFileSync(join(root, "data/build/shop", name), "");
  }
  for (const pick of picks) {
    const done = spawnSync("bash", ["-c", `${pick}\nprintf '%s' "$shop"`], { cwd: root, encoding: "utf8" });
    assert.equal(done.stdout, "data/build/shop/wenmar-open-shop-2026.10.12.sqlite3", pick);
  }
  // `mise run shop-data` writes the full file there and the offline copy below it.
  assert.ok(mise.includes('out="data/build/shop/wenmar-open-shop-$version.sqlite3"'));
  assert.ok(mise.includes('offline="data/build/shop/offline/wenmar-open-shop-$version.sqlite3"'));
  // The image is built from the one directory: `*` in .dockerignore does not cross a `/`.
  const ignored = readFileSync(join(top, ".dockerignore"), "utf8").split("\n").filter((line) => line.includes("data/build/shop"));
  assert.deepEqual(ignored, ["!data/build/shop/wenmar-open-shop-*.sqlite3"]);
  const copied = readFileSync(join(top, "Dockerfile"), "utf8").split("\n").filter((line) => line.startsWith("COPY") && line.includes("data/build/shop"));
  assert.deepEqual(copied, ["COPY --chmod=0444 data/build/shop/wenmar-open-shop-${SHOP_VERSION}.sqlite3 /app/data/wenmar-open-shop.sqlite3"]);
});
