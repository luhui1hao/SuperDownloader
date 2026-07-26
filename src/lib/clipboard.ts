import { readText } from "@tauri-apps/plugin-clipboard-manager";
import { isValidUrl } from "@/lib/platform";

type ClipboardReader = () => Promise<string | null | undefined>;

const URL_CANDIDATE_PATTERN = /https?:\/\/[^\s<>"']+/giu;
const TRAILING_URL_PUNCTUATION = /[),.;!?，。；！？：）】}]+$/u;

export function extractFirstUrl(text: string): string | null {
  const trimmed = text.trim();
  if (isValidUrl(trimmed)) return trimmed;

  for (const match of trimmed.matchAll(URL_CANDIDATE_PATTERN)) {
    const candidate = match[0].replace(TRAILING_URL_PUNCTUATION, "");
    if (isValidUrl(candidate)) return candidate;
  }

  return null;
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
