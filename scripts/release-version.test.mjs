import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

import {
  assertVersionSynchronized,
  readProjectVersions,
  synchronizeVersion,
  validateReleaseVersion,
} from "./release-version.mjs";

async function createFixture(version = "0.2.2") {
  const root = await mkdtemp(path.join(tmpdir(), "super-downloader-release-"));
  await mkdir(path.join(root, "src-tauri"), { recursive: true });
  await mkdir(path.join(root, "crates", "sd-core"), { recursive: true });
  await mkdir(path.join(root, "crates", "sd-ffi"), { recursive: true });

  await writeFile(
    path.join(root, "package.json"),
    `${JSON.stringify({ name: "super-downloader", version }, null, 2)}\n`
  );
  await writeFile(
    path.join(root, "package-lock.json"),
    `${JSON.stringify(
      {
        name: "super-downloader",
        version,
        lockfileVersion: 3,
        packages: { "": { name: "super-downloader", version } },
      },
      null,
      2
    )}\n`
  );
  await writeFile(
    path.join(root, "src-tauri", "tauri.conf.json"),
    `${JSON.stringify({ productName: "SuperDownloader", version }, null, 2)}\n`
  );
  await writeFile(
    path.join(root, "src-tauri", "Cargo.toml"),
    `[package]\nname = "super-downloader"\nversion = "${version}"\nedition = "2021"\n\n[dependencies]\nsd-core = { path = "../crates/sd-core" }\nserde = "1"\n`
  );
  await writeFile(
    path.join(root, "crates", "sd-core", "Cargo.toml"),
    `[package]\nname = "sd-core"\nversion = "${version}"\nedition = "2021"\n\n[dependencies]\nserde = "1"\n`
  );
  await writeFile(
    path.join(root, "crates", "sd-ffi", "Cargo.toml"),
    `[package]\nname = "sd-ffi"\nversion = "${version}"\nedition = "2021"\n\n[dependencies]\nsd-core = { path = "../sd-core" }\n`
  );
  await writeFile(
    path.join(root, "Cargo.lock"),
    `version = 4\n\n[[package]]\nname = "sd-core"\nversion = "${version}"\ndependencies = [\n "serde",\n]\n\n[[package]]\nname = "sd-ffi"\nversion = "${version}"\ndependencies = [\n "sd-core",\n]\n\n[[package]]\nname = "serde"\nversion = "1.0.0"\n\n[[package]]\nname = "super-downloader"\nversion = "${version}"\ndependencies = [\n "sd-core",\n "serde",\n]\n`
  );

  return root;
}

test("synchronizeVersion updates every application version", async () => {
  const root = await createFixture();

  await synchronizeVersion(root, "0.2.3");

  const versions = await readProjectVersions(root);
  assert.deepEqual(new Set(Object.values(versions)), new Set(["0.2.3"]));
  assert.match(
    await readFile(path.join(root, "Cargo.lock"), "utf8"),
    /name = "sd-core"\nversion = "0\.2\.3"[\s\S]*name = "sd-ffi"\nversion = "0\.2\.3"[\s\S]*name = "serde"\nversion = "1\.0\.0"[\s\S]*name = "super-downloader"\nversion = "0\.2\.3"/
  );
});

test("assertVersionSynchronized reports mismatches without writing", async () => {
  const root = await createFixture();
  const packagePath = path.join(root, "package.json");
  const packageJson = JSON.parse(await readFile(packagePath, "utf8"));
  packageJson.version = "0.2.1";
  await writeFile(packagePath, `${JSON.stringify(packageJson, null, 2)}\n`);
  const before = await readFile(packagePath, "utf8");

  await assert.rejects(
    () => assertVersionSynchronized(root, "0.2.2"),
    /package\.json: expected 0\.2\.2, found 0\.2\.1/
  );
  assert.equal(await readFile(packagePath, "utf8"), before);
});

test("validateReleaseVersion accepts only stable semantic versions", () => {
  assert.equal(validateReleaseVersion("1.24.0"), "1.24.0");
  assert.throws(() => validateReleaseVersion("v1.24.0"), /without a leading v/);
  assert.throws(() => validateReleaseVersion("1.24"), /MAJOR.MINOR.PATCH/);
  assert.throws(() => validateReleaseVersion("01.2.3"), /MAJOR.MINOR.PATCH/);
  assert.throws(() => validateReleaseVersion("1.2.3-beta.1"), /MAJOR.MINOR.PATCH/);
});
