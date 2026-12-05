import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const APPLICATION_PACKAGE = "super-downloader";
const CORE_PACKAGE = "sd-core";
const FFI_PACKAGE = "sd-ffi";

const PROJECT_FILES = {
  packageJson: "package.json",
  packageLock: "package-lock.json",
  tauriConfig: path.join("src-tauri", "tauri.conf.json"),
  cargoManifest: path.join("src-tauri", "Cargo.toml"),
  coreCargoManifest: path.join("crates", "sd-core", "Cargo.toml"),
  ffiCargoManifest: path.join("crates", "sd-ffi", "Cargo.toml"),
  cargoLock: "Cargo.lock",
};

function detectEol(contents) {
  return contents.includes("\r\n") ? "\r\n" : "\n";
}

function formatJson(value, original) {
  const eol = detectEol(original);
  return `${JSON.stringify(value, null, 2).replaceAll("\n", eol)}${eol}`;
}

function findNamedPackageBlock(contents, tableHeader, packageName, fileLabel) {
  const lines = contents.split(/\r?\n/);

  for (let start = 0; start < lines.length; start += 1) {
    if (lines[start].trim() !== tableHeader) continue;

    let end = start + 1;
    while (end < lines.length && !/^\s*\[.*\]\s*$/.test(lines[end])) {
      end += 1;
    }

    const nameLine = lines
      .slice(start + 1, end)
      .find((line) => /^\s*name\s*=\s*"([^"]+)"\s*$/.test(line));
    const name = nameLine?.match(/^\s*name\s*=\s*"([^"]+)"\s*$/)?.[1];
    if (name !== packageName) continue;

    const versionIndex = lines
      .slice(start + 1, end)
      .findIndex((line) => /^\s*version\s*=\s*"[^"]+"\s*$/.test(line));
    if (versionIndex === -1) {
      throw new Error(`${fileLabel}: package ${packageName} has no version`);
    }

    return { lines, versionIndex: start + 1 + versionIndex };
  }

  throw new Error(`${fileLabel}: package ${packageName} was not found`);
}

function readTomlPackageVersion(contents, tableHeader, packageName, fileLabel) {
  const { lines, versionIndex } = findNamedPackageBlock(
    contents,
    tableHeader,
    packageName,
    fileLabel
  );
  return lines[versionIndex].match(/^\s*version\s*=\s*"([^"]+)"\s*$/)[1];
}

function updateTomlPackageVersion(contents, tableHeader, packageName, version, fileLabel) {
  const eol = detectEol(contents);
  const hasTrailingNewline = /\r?\n$/.test(contents);
  const { lines, versionIndex } = findNamedPackageBlock(
    contents,
    tableHeader,
    packageName,
    fileLabel
  );
  lines[versionIndex] = lines[versionIndex].replace(
    /^(\s*version\s*=\s*")[^"]+("\s*)$/,
    `$1${version}$2`
  );
  if (hasTrailingNewline && lines.at(-1) !== "") lines.push("");
  if (!hasTrailingNewline && lines.at(-1) === "") lines.pop();
  return lines.join(eol);
}

async function readJson(filePath) {
  const contents = await readFile(filePath, "utf8");
  return { contents, value: JSON.parse(contents) };
}

export function validateReleaseVersion(input) {
  if (typeof input !== "string" || input.length === 0) {
    throw new Error("Release version is required in MAJOR.MINOR.PATCH format");
  }
  if (input.startsWith("v")) {
    throw new Error("Release version must be provided without a leading v");
  }
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(input)) {
    throw new Error("Release version must use stable MAJOR.MINOR.PATCH format");
  }
  return input;
}

export async function readProjectVersions(root) {
  const packageJson = await readJson(path.join(root, PROJECT_FILES.packageJson));
  const packageLock = await readJson(path.join(root, PROJECT_FILES.packageLock));
  const tauriConfig = await readJson(path.join(root, PROJECT_FILES.tauriConfig));
  const cargoManifestPath = path.join(root, PROJECT_FILES.cargoManifest);
  const coreCargoManifestPath = path.join(root, PROJECT_FILES.coreCargoManifest);
  const ffiCargoManifestPath = path.join(root, PROJECT_FILES.ffiCargoManifest);
  const cargoLockPath = path.join(root, PROJECT_FILES.cargoLock);
  const [cargoManifest, coreCargoManifest, ffiCargoManifest, cargoLock] = await Promise.all([
    readFile(cargoManifestPath, "utf8"),
    readFile(coreCargoManifestPath, "utf8"),
    readFile(ffiCargoManifestPath, "utf8"),
    readFile(cargoLockPath, "utf8"),
  ]);

  return {
    "package.json": packageJson.value.version,
    "package-lock.json": packageLock.value.version,
    "package-lock.json packages root": packageLock.value.packages?.[""]?.version,
    "src-tauri/tauri.conf.json": tauriConfig.value.version,
    "src-tauri/Cargo.toml": readTomlPackageVersion(
      cargoManifest,
      "[package]",
      APPLICATION_PACKAGE,
      PROJECT_FILES.cargoManifest
    ),
    "crates/sd-core/Cargo.toml": readTomlPackageVersion(
      coreCargoManifest,
      "[package]",
      CORE_PACKAGE,
      PROJECT_FILES.coreCargoManifest
    ),
    "crates/sd-ffi/Cargo.toml": readTomlPackageVersion(
      ffiCargoManifest,
      "[package]",
      FFI_PACKAGE,
      PROJECT_FILES.ffiCargoManifest
    ),
    "Cargo.lock (super-downloader)": readTomlPackageVersion(
      cargoLock,
      "[[package]]",
      APPLICATION_PACKAGE,
      PROJECT_FILES.cargoLock
    ),
    "Cargo.lock (sd-core)": readTomlPackageVersion(
      cargoLock,
      "[[package]]",
      CORE_PACKAGE,
      PROJECT_FILES.cargoLock
    ),
    "Cargo.lock (sd-ffi)": readTomlPackageVersion(
      cargoLock,
      "[[package]]",
      FFI_PACKAGE,
      PROJECT_FILES.cargoLock
    ),
  };
}

export async function assertVersionSynchronized(root, input) {
  const version = validateReleaseVersion(input);
  const versions = await readProjectVersions(root);
  const mismatches = Object.entries(versions)
    .filter(([, found]) => found !== version)
    .map(([file, found]) => `${file}: expected ${version}, found ${found ?? "missing"}`);

  if (mismatches.length > 0) {
    throw new Error(`Release versions are not synchronized:\n${mismatches.join("\n")}`);
  }

  return version;
}

export async function synchronizeVersion(root, input) {
  const version = validateReleaseVersion(input);
  const packageJsonPath = path.join(root, PROJECT_FILES.packageJson);
  const packageLockPath = path.join(root, PROJECT_FILES.packageLock);
  const tauriConfigPath = path.join(root, PROJECT_FILES.tauriConfig);
  const cargoManifestPath = path.join(root, PROJECT_FILES.cargoManifest);
  const coreCargoManifestPath = path.join(root, PROJECT_FILES.coreCargoManifest);
  const ffiCargoManifestPath = path.join(root, PROJECT_FILES.ffiCargoManifest);
  const cargoLockPath = path.join(root, PROJECT_FILES.cargoLock);

  const [
    packageJson,
    packageLock,
    tauriConfig,
    cargoManifest,
    coreCargoManifest,
    ffiCargoManifest,
    cargoLock,
  ] = await Promise.all([
    readJson(packageJsonPath),
    readJson(packageLockPath),
    readJson(tauriConfigPath),
    readFile(cargoManifestPath, "utf8"),
    readFile(coreCargoManifestPath, "utf8"),
    readFile(ffiCargoManifestPath, "utf8"),
    readFile(cargoLockPath, "utf8"),
  ]);

  packageJson.value.version = version;
  packageLock.value.version = version;
  if (!packageLock.value.packages?.[""]) {
    throw new Error("package-lock.json: packages root is missing");
  }
  packageLock.value.packages[""].version = version;
  tauriConfig.value.version = version;

  let updatedCargoLock = updateTomlPackageVersion(
    cargoLock,
    "[[package]]",
    APPLICATION_PACKAGE,
    version,
    PROJECT_FILES.cargoLock
  );
  updatedCargoLock = updateTomlPackageVersion(
    updatedCargoLock,
    "[[package]]",
    CORE_PACKAGE,
    version,
    PROJECT_FILES.cargoLock
  );
  updatedCargoLock = updateTomlPackageVersion(
    updatedCargoLock,
    "[[package]]",
    FFI_PACKAGE,
    version,
    PROJECT_FILES.cargoLock
  );

  await Promise.all([
    writeFile(packageJsonPath, formatJson(packageJson.value, packageJson.contents)),
    writeFile(packageLockPath, formatJson(packageLock.value, packageLock.contents)),
    writeFile(tauriConfigPath, formatJson(tauriConfig.value, tauriConfig.contents)),
    writeFile(
      cargoManifestPath,
      updateTomlPackageVersion(
        cargoManifest,
        "[package]",
        APPLICATION_PACKAGE,
        version,
        PROJECT_FILES.cargoManifest
      )
    ),
    writeFile(
      coreCargoManifestPath,
      updateTomlPackageVersion(
        coreCargoManifest,
        "[package]",
        CORE_PACKAGE,
        version,
        PROJECT_FILES.coreCargoManifest
      )
    ),
    writeFile(
      ffiCargoManifestPath,
      updateTomlPackageVersion(
        ffiCargoManifest,
        "[package]",
        FFI_PACKAGE,
        version,
        PROJECT_FILES.ffiCargoManifest
      )
    ),
    writeFile(cargoLockPath, updatedCargoLock),
  ]);

  await assertVersionSynchronized(root, version);
  return version;
}

function parseArguments(args) {
  const check = args.includes("--check");
  const unknownOptions = args.filter((arg) => arg.startsWith("-") && arg !== "--check");
  if (unknownOptions.length > 0) {
    throw new Error(`Unknown option: ${unknownOptions[0]}`);
  }
  const versions = args.filter((arg) => !arg.startsWith("-"));
  if (versions.length !== 1) {
    throw new Error("Usage: node scripts/release-version.mjs [--check] MAJOR.MINOR.PATCH");
  }
  return { check, version: versions[0] };
}

async function main() {
  const { check, version } = parseArguments(process.argv.slice(2));
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  if (check) {
    await assertVersionSynchronized(root, version);
    console.log(`Release version ${version} is synchronized.`);
    return;
  }

  await synchronizeVersion(root, version);
  console.log(`Prepared SuperDownloader ${version}.`);
}

const isMain =
  process.argv[1] &&
  path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));

if (isMain) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
