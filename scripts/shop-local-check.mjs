#!/usr/bin/env node
// Compares a shop file just built by `mise run shop-data` with the one
// config/deploy.yml names, by the same rules a release is held to
// (scripts/shop-datasets-check.mjs): a dataset the deployed file has must not
// be missing, empty, or down to fewer than half its rows.
//
//   node scripts/shop-local-check.mjs <new shop file .sqlite3> <deployed shop file .sqlite3>
//
// Both are full files (the ones the server reads), so every dataset is
// compared. Exits 1 and names each dataset when the new file lost one, and 2
// when a file cannot be read.
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [newer, deployed] = process.argv.slice(2);
if (newer === undefined || deployed === undefined) {
  console.error("usage: node scripts/shop-local-check.mjs <new shop file .sqlite3> <deployed shop file .sqlite3>");
  process.exit(2);
}

let DatabaseSync;
try {
  ({ DatabaseSync } = await import("node:sqlite"));
} catch {
  console.error("shop-local-check: this needs node:sqlite: Node 22.16 or later.");
  process.exit(2);
}

/** A manifest with one file's datasets, as shop-datasets-check.mjs reads it. */
function manifest(file) {
  try {
    const database = new DatabaseSync(file, { readOnly: true });
    try {
      const meta = Object.fromEntries(
        database
          .prepare("SELECT key, value FROM meta WHERE key IN ('data_version', 'datasets')")
          .all()
          .map((row) => [row.key, row.value]),
      );
      return { data_version: meta.data_version ?? file, datasets: JSON.parse(meta.datasets ?? "{}") };
    } finally {
      database.close();
    }
  } catch (error) {
    console.error(`shop-local-check: cannot read ${file}: ${error.message}`);
    process.exit(2);
  }
}

const directory = mkdtempSync(join(tmpdir(), "shop-local-check-"));
try {
  const now = join(directory, "new.json");
  const before = join(directory, "deployed.json");
  writeFileSync(now, JSON.stringify(manifest(newer)));
  writeFileSync(before, JSON.stringify(manifest(deployed)));
  const check = join(dirname(fileURLToPath(import.meta.url)), "shop-datasets-check.mjs");
  const result = spawnSync(process.execPath, [check, now, before], { stdio: "inherit" });
  process.exitCode = result.status ?? 2;
} finally {
  rmSync(directory, { recursive: true, force: true });
}
