#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");
const srcDir = path.join(rootDir, "browser-extension");
const outBase = path.join(rootDir, "dist", "extensions");
const isStoreBuild = process.argv.includes("--store");

const FIREFOX_ADDON_ID = "superdownloader@luhui.dev";

function shouldCopy(name) {
  if (name.startsWith(".")) return false;
  if (name.endsWith(".test.mjs") || name.endsWith(".test.js")) return false;
  if (name.toLowerCase() === "readme.md") return false;
  return true;
}

function copyTree(from, to) {
  fs.mkdirSync(to, { recursive: true });
  for (const entry of fs.readdirSync(from, { withFileTypes: true })) {
    if (!shouldCopy(entry.name)) continue;
    const srcPath = path.join(from, entry.name);
    const dstPath = path.join(to, entry.name);
    if (entry.isDirectory()) {
      copyTree(srcPath, dstPath);
    } else if (entry.isFile()) {
      fs.copyFileSync(srcPath, dstPath);
    }
  }
}

function tryZip(folder, zipPath) {
  try {
    if (fs.existsSync(zipPath)) fs.unlinkSync(zipPath);
    if (process.platform === "win32") {
      execFileSync(
        "powershell",
        [
          "-NoProfile",
          "-Command",
          `Compress-Archive -Path "${folder}\\*" -DestinationPath "${zipPath}" -Force`,
        ],
        { stdio: "ignore" }
      );
    } else {
      execFileSync("zip", ["-rq", zipPath, "."], { cwd: folder, stdio: "ignore" });
    }
    return true;
  } catch {
    return false;
  }
}

const baseManifest = JSON.parse(
  fs.readFileSync(path.join(srcDir, "manifest.json"), "utf8")
);

fs.rmSync(outBase, { recursive: true, force: true });
fs.mkdirSync(outBase, { recursive: true });

const targets = [
  {
    name: "chrome",
    transform(m) {
      const next = structuredClone(m);
      if (isStoreBuild) {
        delete next.key;
      }
      return next;
    },
  },
  {
    name: "edge",
    transform(m) {
      const next = structuredClone(m);
      if (isStoreBuild) {
        delete next.key;
      }
      return next;
    },
  },
  {
    name: "firefox",
    transform(m) {
      const next = structuredClone(m);
      delete next.key;
      next.background = {
        scripts: ["background.js"],
      };
      next.browser_specific_settings = {
        gecko: {
          id: FIREFOX_ADDON_ID,
          strict_min_version: "121.0",
        },
      };
      return next;
    },
  },
  {
    name: "safari",
    transform(m) {
      const next = structuredClone(m);
      delete next.key;
      return next;
    },
  },
];

for (const target of targets) {
  const targetDir = path.join(outBase, target.name);
  copyTree(srcDir, targetDir);
  const manifest = target.transform(baseManifest);
  fs.writeFileSync(
    path.join(targetDir, "manifest.json"),
    `${JSON.stringify(manifest, null, 2)}\n`,
    "utf8"
  );
  const zipPath = path.join(
    outBase,
    `superdownloader-extension-${target.name}-v${manifest.version}.zip`
  );
  const zipped = tryZip(targetDir, zipPath);
  console.log(
    `[extensions] Built ${target.name} v${manifest.version} -> ${path.relative(rootDir, targetDir)}${
      zipped ? ` (+ ${path.basename(zipPath)})` : ""
    }`
  );
}

const safariReadme = `# Safari Web Extension Packaging

Run on macOS with Xcode installed:

\`\`\`bash
xcrun safari-web-extension-converter dist/extensions/safari \\
  --project-location dist/extensions/safari-xcode \\
  --app-name "SuperDownloader for Safari" \\
  --bundle-identifier com.luhui.superdownloader.safari \\
  --macos-only --no-open
\`\`\`
`;
fs.writeFileSync(path.join(outBase, "SAFARI_BUILD.md"), safariReadme, "utf8");
