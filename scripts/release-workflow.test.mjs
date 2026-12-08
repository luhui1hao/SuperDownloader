import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const releaseWorkflowPath = path.join(root, ".github", "workflows", "release-windows.yml");
const warmupWorkflowPath = path.join(root, ".github", "workflows", "cache-warmup.yml");

async function readWorkflow(filePath) {
  return readFile(filePath, "utf8");
}

test("releases are triggered only by version tags", async () => {
  const source = await readWorkflow(releaseWorkflowPath);
  assert.match(source, /on:\s*\n\s*push:\s*\n\s*tags:\s*\n\s*- ["']v\*["']/);
  assert.doesNotMatch(source, /workflow_dispatch:/);
  assert.match(source, /runs-on:\s*windows-latest/);
  assert.match(source, /runs-on:\s*macos-latest/);
  assert.match(source, /permissions:\s*\n\s*contents:\s*write/);
});

test("workflow validates versions before building on both platforms", async () => {
  const source = await readWorkflow(releaseWorkflowPath);
  const winValidation = source.indexOf("npm run release:prepare -- --check $version");
  const winBuild = source.indexOf("npx tauri build --bundles nsis");
  assert.notEqual(winValidation, -1);
  assert.notEqual(winBuild, -1);
  assert.ok(winValidation < winBuild, "Windows version validation must run before build");

  const macValidation = source.indexOf('npm run release:prepare -- --check "$version"');
  const macBuild = source.indexOf("npx tauri build --target aarch64-apple-darwin --bundles app,dmg");
  assert.notEqual(macValidation, -1);
  assert.notEqual(macBuild, -1);
  assert.ok(macValidation < macBuild, "macOS version validation must run before build");
});

test("Windows and macOS build in parallel and publish atomically", async () => {
  const source = await readWorkflow(releaseWorkflowPath);
  const macJobStart = source.indexOf("release-macos:");
  const publishJobStart = source.indexOf("publish-release:");
  assert.notEqual(macJobStart, -1);
  assert.notEqual(publishJobStart, -1);

  const macSection = source.slice(macJobStart, publishJobStart);
  assert.doesNotMatch(
    macSection,
    /needs:\s*release-windows/,
    "macOS build should run in parallel with Windows"
  );

  const publishSection = source.slice(publishJobStart);
  assert.match(publishSection, /needs:\s*\n\s*-\s*release-windows\s*\n\s*-\s*release-macos/);
  assert.match(publishSection, /node scripts\/generate-latest-json\.mjs/);
  assert.match(publishSection, /gh release create/);
  assert.match(publishSection, /xattr -cr \/Applications\/SuperDownloader\.app/);
});

test("workflow signs both platforms with Tauri signing secrets", async () => {
  const source = await readWorkflow(releaseWorkflowPath);
  const keyMatches = source.match(
    /TAURI_SIGNING_PRIVATE_KEY:\s*\$\{\{\s*secrets\.TAURI_SIGNING_PRIVATE_KEY\s*\}\}/g
  );
  const passwordMatches = source.match(
    /TAURI_SIGNING_PRIVATE_KEY_PASSWORD:\s*\$\{\{\s*secrets\.TAURI_SIGNING_PRIVATE_KEY_PASSWORD\s*\}\}/g
  );
  assert.equal(keyMatches?.length, 2);
  assert.equal(passwordMatches?.length, 2);
  assert.match(source, /npm run prepare:sidecars:mac/);
  assert.match(source, /compression-level:\s*0/);
});

test("release workflow shares master warmup Rust and sidecar cache keys without saving tag caches", async () => {
  const releaseSource = await readWorkflow(releaseWorkflowPath);
  const warmupSource = await readWorkflow(warmupWorkflowPath);

  for (const sharedKey of ["desktop-release-windows", "desktop-release-macos"]) {
    assert.match(releaseSource, new RegExp(`shared-key:\\s*${sharedKey}`));
    assert.match(warmupSource, new RegExp(`shared-key:\\s*${sharedKey}`));
  }

  const saveFalseMatches = releaseSource.match(/save-if:\s*false/g);
  assert.equal(saveFalseMatches?.length, 2, "tag builds should skip saving unreadable tag-scoped caches");
  assert.match(warmupSource, /branches:\s*\n\s*-\s*master/);
  assert.match(warmupSource, /schedule:/);
  assert.match(warmupSource, /save-if:\s*\$\{\{\s*github\.ref == 'refs\/heads\/master'\s*\}\}/);
  assert.match(releaseSource, /actions\/cache\/restore@v4/);
});
