import { readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";

function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (!token.startsWith("--")) {
      throw new Error(`Unexpected positional argument: ${token}`);
    }
    const key = token.slice(2);
    const value = argv[i + 1];
    if (!value || value.startsWith("--")) {
      throw new Error(`Missing value for --${key}`);
    }
    args[key] = value;
    i += 1;
  }
  return args;
}

async function findSingleFile(dir, predicate, label) {
  const entries = await readdir(dir, { withFileTypes: true });
  const matches = entries
    .filter((entry) => entry.isFile() && predicate(entry.name))
    .map((entry) => entry.name)
    .sort();
  if (matches.length !== 1) {
    throw new Error(
      `Expected exactly one ${label} in ${dir}, found ${matches.length}${matches.length ? ` (${matches.join(", ")})` : ""}`
    );
  }
  return matches[0];
}

async function readSignature(filePath) {
  const sig = (await readFile(filePath, "utf8")).trim();
  if (!sig) {
    throw new Error(`Signature file is empty: ${filePath}`);
  }
  return sig;
}

export async function generateLatestJson({
  version,
  tag,
  repo,
  windowsDir,
  macosDir,
  notes,
  pubDate = new Date().toISOString(),
}) {
  if (!version) throw new Error("Missing required option: version");
  if (!tag) throw new Error("Missing required option: tag");
  if (!repo) throw new Error("Missing required option: repo");
  if (!windowsDir) throw new Error("Missing required option: windowsDir");
  if (!macosDir) throw new Error("Missing required option: macosDir");

  const windowsInstaller = await findSingleFile(
    windowsDir,
    (name) => name.endsWith("-setup.exe"),
    "Windows NSIS installer (-setup.exe)"
  );
  const windowsSigFile = `${windowsInstaller}.sig`;
  const windowsSignature = await readSignature(path.join(windowsDir, windowsSigFile));

  const macosUpdater = await findSingleFile(
    macosDir,
    (name) => name.endsWith(".app.tar.gz"),
    "macOS updater archive (.app.tar.gz)"
  );
  const macosSigFile = `${macosUpdater}.sig`;
  const macosSignature = await readSignature(path.join(macosDir, macosSigFile));

  const baseUrl = `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}`;
  const windowsUrl = `${baseUrl}/${encodeURIComponent(windowsInstaller)}`;
  const macosUrl = `${baseUrl}/${encodeURIComponent(macosUpdater)}`;

  return {
    version,
    notes: notes ?? "",
    pub_date: pubDate,
    platforms: {
      "windows-x86_64": {
        signature: windowsSignature,
        url: windowsUrl,
      },
      "windows-x86_64-nsis": {
        signature: windowsSignature,
        url: windowsUrl,
      },
      "darwin-aarch64": {
        signature: macosSignature,
        url: macosUrl,
      },
      "darwin-aarch64-app": {
        signature: macosSignature,
        url: macosUrl,
      },
    },
  };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const notes = args["notes-file"]
    ? (await readFile(args["notes-file"], "utf8")).trim()
    : (args.notes ?? "");

  const manifest = await generateLatestJson({
    version: args.version,
    tag: args.tag,
    repo: args.repo,
    windowsDir: args["windows-dir"],
    macosDir: args["macos-dir"],
    notes,
    pubDate: args["pub-date"] || new Date().toISOString(),
  });

  if (!args.out) {
    throw new Error("Missing required option: --out");
  }
  await writeFile(args.out, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  console.log(`Generated ${args.out} for ${args.tag} (${Object.keys(manifest.platforms).length} platform entries)`);
}

if (import.meta.url === `file://${process.argv[1]}` || process.argv[1]?.endsWith("generate-latest-json.mjs")) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  });
}
