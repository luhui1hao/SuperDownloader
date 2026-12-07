import type { DownloadTask } from "@/stores/downloadStore";

const TRACKING_PARAMS = new Set([
  "si",
  "spm_id_from",
  "vd_source",
  "from_spmid",
  "from",
  "feature",
  "pp",
  "s",
  "t",
  "igsh",
  "igshid",
  "fbclid",
  "gclid",
]);

function extractMagnetInfoHash(raw: string): string | null {
  const match = raw.match(/(?:^|[?&])xt=urn:btih:([a-zA-Z0-9]{32,40})(?:&|$)/i);
  return match ? match[1].toLowerCase() : null;
}

export function normalizeComparableUrl(rawUrl: string): string {
  const trimmed = rawUrl.trim();
  if (!trimmed) return "";

  if (trimmed.toLowerCase().startsWith("magnet:")) {
    const hash = extractMagnetInfoHash(trimmed);
    return hash ? `magnet:${hash}` : trimmed.toLowerCase();
  }

  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    return trimmed.replace(/\/+$/, "").toLowerCase();
  }

  let host = parsed.hostname.toLowerCase().replace(/^www\./, "");
  if (host === "twitter.com" || host === "mobile.twitter.com") {
    host = "x.com";
  }
  if (host === "m.youtube.com" || host === "music.youtube.com") {
    host = "youtube.com";
  }

  // Canonicalize youtu.be/<id> -> youtube.com/watch?v=<id>
  if (host === "youtu.be") {
    const videoId = parsed.pathname.split("/").filter(Boolean)[0];
    if (videoId) {
      return `youtube.com/watch?v=${videoId}`;
    }
  }

  // Canonicalize youtube.com/shorts/<id> -> youtube.com/watch?v=<id>
  if (host === "youtube.com") {
    const shortsMatch = parsed.pathname.match(/^\/shorts\/([^/?#]+)/);
    if (shortsMatch?.[1]) {
      return `youtube.com/watch?v=${shortsMatch[1]}`;
    }
    const v = parsed.searchParams.get("v");
    if (parsed.pathname === "/watch" && v) {
      return `youtube.com/watch?v=${v}`;
    }
  }

  const keptParams: Array<[string, string]> = [];
  for (const [key, value] of parsed.searchParams.entries()) {
    const lowerKey = key.toLowerCase();
    if (lowerKey.startsWith("utm_") || TRACKING_PARAMS.has(lowerKey)) {
      continue;
    }
    keptParams.push([key, value]);
  }
  keptParams.sort(([aKey, aVal], [bKey, bVal]) =>
    aKey === bKey ? aVal.localeCompare(bVal) : aKey.localeCompare(bKey)
  );

  const path = parsed.pathname.replace(/\/+$/, "") || "/";
  const query = keptParams
    .map(([key, value]) => `${encodeURIComponent(key)}=${encodeURIComponent(value)}`)
    .join("&");

  return query ? `${host}${path}?${query}` : `${host}${path}`;
}

export function findDuplicateCompletedTask(
  tasks: DownloadTask[],
  rawUrl: string
): DownloadTask | null {
  const target = normalizeComparableUrl(rawUrl);
  if (!target) return null;

  let best: DownloadTask | null = null;
  for (const task of tasks) {
    if (task.status !== "Completed" || task.file_missing) {
      continue;
    }
    const matchesTaskUrl = normalizeComparableUrl(task.url) === target;
    const matchesGroupUrl =
      !!task.group_url && normalizeComparableUrl(task.group_url) === target;
    if (!matchesTaskUrl && !matchesGroupUrl) {
      continue;
    }
    if (!best || task.created_at > best.created_at) {
      best = task;
    }
  }

  return best;
}
