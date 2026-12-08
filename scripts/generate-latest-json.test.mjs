import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { generateLatestJson } from "./generate-latest-json.mjs";

test("generates updater latest.json matching Tauri v2 Windows NSIS and macOS aarch64 schema", async () => {
  const tempRoot = await mkdtemp(path.join(os.tmpdir(), "sd-latest-json-"));
  const winDir = path.join(tempRoot, "win");
  const macDir = path.join(tempRoot, "mac");

  try {
    await import("node:fs/promises").then(({ mkdir }) =>
      Promise.all([mkdir(winDir), mkdir(macDir)])
    );

    await writeFile(path.join(winDir, "SuperDownloader_0.3.1_x64-setup.exe"), "exe");
    await writeFile(
      path.join(winDir, "SuperDownloader_0.3.1_x64-setup.exe.sig"),
      "WIN_SIG_BASE64\n"
    );
    await writeFile(path.join(macDir, "SuperDownloader_0.3.1_aarch64.dmg"), "dmg");
    await writeFile(path.join(macDir, "SuperDownloader_aarch64.app.tar.gz"), "tar");
    await writeFile(
      path.join(macDir, "SuperDownloader_aarch64.app.tar.gz.sig"),
      "MAC_SIG_BASE64\n"
    );

    const manifest = await generateLatestJson({
      version: "0.3.1",
      tag: "v0.3.1",
      repo: "luhui1hao/SuperDownloader",
      windowsDir: winDir,
      macosDir: macDir,
      notes: "Release notes body",
      pubDate: "2026-12-08T05:00:00.000Z",
    });

    assert.deepEqual(manifest, {
      version: "0.3.1",
      notes: "Release notes body",
      pub_date: "2026-12-08T05:00:00.000Z",
      platforms: {
        "windows-x86_64": {
          signature: "WIN_SIG_BASE64",
          url: "https://github.com/luhui1hao/SuperDownloader/releases/download/v0.3.1/SuperDownloader_0.3.1_x64-setup.exe",
        },
        "windows-x86_64-nsis": {
          signature: "WIN_SIG_BASE64",
          url: "https://github.com/luhui1hao/SuperDownloader/releases/download/v0.3.1/SuperDownloader_0.3.1_x64-setup.exe",
        },
        "darwin-aarch64": {
          signature: "MAC_SIG_BASE64",
          url: "https://github.com/luhui1hao/SuperDownloader/releases/download/v0.3.1/SuperDownloader_aarch64.app.tar.gz",
        },
        "darwin-aarch64-app": {
          signature: "MAC_SIG_BASE64",
          url: "https://github.com/luhui1hao/SuperDownloader/releases/download/v0.3.1/SuperDownloader_aarch64.app.tar.gz",
        },
      },
    });
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("rejects missing signature file", async () => {
  const tempRoot = await mkdtemp(path.join(os.tmpdir(), "sd-latest-json-err-"));
  const winDir = path.join(tempRoot, "win");
  const macDir = path.join(tempRoot, "mac");

  try {
    await import("node:fs/promises").then(({ mkdir }) =>
      Promise.all([mkdir(winDir), mkdir(macDir)])
    );
    await writeFile(path.join(winDir, "SuperDownloader_0.3.1_x64-setup.exe"), "exe");
    await writeFile(path.join(macDir, "SuperDownloader_aarch64.app.tar.gz"), "tar");
    await writeFile(path.join(macDir, "SuperDownloader_aarch64.app.tar.gz.sig"), "MAC");

    await assert.rejects(
      () =>
        generateLatestJson({
          version: "0.3.1",
          tag: "v0.3.1",
          repo: "luhui1hao/SuperDownloader",
          windowsDir: winDir,
          macosDir: macDir,
          notes: "",
        }),
      /ENOENT/
    );
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});
