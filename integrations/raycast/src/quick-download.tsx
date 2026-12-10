import { Clipboard, getPreferenceValues, LaunchProps, showHUD } from "@raycast/api";

interface Preferences {
  apiPort: string;
  apiToken?: string;
}

interface Args {
  url?: string;
}

export default async function Command(props: LaunchProps<{ arguments: Args }>) {
  const { apiPort, apiToken } = getPreferenceValues<Preferences>();
  const rawInput = (props.arguments.url || (await Clipboard.readText()) || "").trim();
  const match = rawInput.match(/(?:https?:\/\/|magnet:\?)[^\s"'<>]+/i);
  const url = match ? match[0] : "";

  if (!url) {
    await showHUD("SuperDownloader: No valid URL found in arguments or clipboard");
    return;
  }

  const headers: Record<string, string> = {
    "Content-Type": "application/json",
  };
  if (apiToken?.trim()) {
    headers.Authorization = `Bearer ${apiToken.trim()}`;
  }

  try {
    const resp = await fetch(`http://127.0.0.1:${apiPort || "17890"}/api/download`, {
      method: "POST",
      headers,
      body: JSON.stringify({ url, mode: url.startsWith("magnet:") ? "torrent" : "media" }),
    });
    if (!resp.ok) {
      await showHUD(`SuperDownloader API error: HTTP ${resp.status}`);
      return;
    }
    await showHUD("SuperDownloader: Download queued");
  } catch (err) {
    await showHUD(`SuperDownloader unreachable: ${err instanceof Error ? err.message : String(err)}`);
  }
}
