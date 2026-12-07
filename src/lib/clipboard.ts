import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { isDownloadSourceUrl } from "@/lib/platform";

type ClipboardReader = () => Promise<string | null | undefined>;
type ClipboardWriter = (text: string) => Promise<void>;

const URL_CANDIDATE_PATTERN =
  /(?:https?|magnet):[^\s<>"'\u3000-\u303F\uFF00-\uFFEF\u4E00-\u9FFF]+/giu;
const TRAILING_URL_PUNCTUATION = /[),.;!?，。；！？：）】}]+$/u;

export function extractFirstUrl(text: string): string | null {
  const trimmed = text.trim();
  if (isDownloadSourceUrl(trimmed)) return trimmed;

  for (const match of trimmed.matchAll(URL_CANDIDATE_PATTERN)) {
    const candidate = match[0].replace(TRAILING_URL_PUNCTUATION, "");
    if (isDownloadSourceUrl(candidate)) return candidate;
  }

  return null;
}

export function extractAllUrls(text: string): string[] {
  const seen = new Set<string>();
  const urls: string[] = [];
  for (const match of text.matchAll(URL_CANDIDATE_PATTERN)) {
    const candidate = match[0].replace(TRAILING_URL_PUNCTUATION, "");
    if (isDownloadSourceUrl(candidate) && !seen.has(candidate)) {
      seen.add(candidate);
      urls.push(candidate);
    }
  }
  return urls;
}

export async function readClipboardUrl(
  reader: ClipboardReader = readText
): Promise<string> {
  let text: string;
  try {
    text = (await reader())?.trim() || "";
  } catch {
    throw new Error("无法读取剪贴板，请检查应用权限");
  }

  if (!text) throw new Error("剪贴板中没有内容");
  const url = extractFirstUrl(text);
  if (!url) throw new Error("剪贴板内容中没有有效链接");
  return url;
}

export async function writeClipboardText(
  text: string,
  writer: ClipboardWriter = writeText
): Promise<void> {
  const value = text.trim();
  if (!value) throw new Error("没有可复制的链接");

  try {
    await writer(value);
  } catch {
    throw new Error("无法复制链接，请检查应用权限");
  }
}
