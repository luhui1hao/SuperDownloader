import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const workflowPath = path.join(root, ".github", "workflows", "release-windows.yml");

async function workflow() {
  return readFile(workflowPath, "utf8");
}

test("Windows releases are triggered only by version tags", async () => {
  const source = await workflow();
  assert.match(source, /on:\s*\n\s*push:\s*\n\s*tags:\s*\n\s*- ["']v\*["']/);
  assert.doesNotMatch(source, /workflow_dispatch:/);
  assert.match(source, /runs-on:\s*windows-latest/);
  assert.match(source, /permissions:\s*\n\s*contents:\s*write/);
});

test("workflow validates versions before building", async () => {
  const source = await workflow();
  const validation = source.indexOf("npm run release:prepare -- --check");
  const build = source.indexOf("tauri-apps/tauri-action@v0");
  assert.notEqual(validation, -1);
  assert.notEqual(build, -1);
  assert.ok(validation < build, "version validation must run before the Tauri build");
  assert.match(source, /github\.ref_name/);
});

test("workflow signs and publishes NSIS updater artifacts", async () => {
  const source = await workflow();
  assert.match(
    source,
    /TAURI_SIGNING_PRIVATE_KEY:\s*\$\{\{\s*secrets\.TAURI_SIGNING_PRIVATE_KEY\s*\}\}/
  );
  assert.match(
    source,
    /TAURI_SIGNING_PRIVATE_KEY_PASSWORD:\s*\$\{\{\s*secrets\.TAURI_SIGNING_PRIVATE_KEY_PASSWORD\s*\}\}/
  );
  assert.match(source, /args:\s*["']?--bundles nsis["']?/);
  assert.match(source, /releaseDraft:\s*false/);
  assert.match(source, /prerelease:\s*false/);
  assert.match(source, /updaterJsonPreferNsis:\s*true/);
});

test("workflow also builds and publishes macOS Apple Silicon artifacts after Windows", async () => {
  const source = await workflow();
  assert.match(source, /release-macos:/);
  assert.match(source, /needs:\s*release-windows/);
  assert.match(source, /runs-on:\s*macos-latest/);
  assert.match(source, /npm run prepare:sidecars:mac/);
  assert.match(source, /args:\s*["']--target aarch64-apple-darwin --bundles app,dmg["']/);
  assert.match(source, /xattr -cr \/Applications\/SuperDownloader\.app/);
});
