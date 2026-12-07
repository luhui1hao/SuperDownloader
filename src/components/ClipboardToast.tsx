import { useCallback, useEffect, useRef, useState } from "react";
import { ClipboardCheck, Download, Magnet, X } from "lucide-react";
import { readClipboardUrl } from "@/lib/clipboard";
import { detectPlatform } from "@/lib/platform";
import { useT } from "@/lib/i18n";
import { useDownloadStore } from "@/stores/downloadStore";

export function ClipboardToast({
  onSelectTab,
}: {
  onSelectTab: (tab: "downloads" | "files") => void;
}) {
  const { t } = useT();
  const {
    config,
    inputUrl,
    tasks,
    setInputUrl,
    parseUrl,
    startTorrentDownload,
  } = useDownloadStore();

  const [detectedUrl, setDetectedUrl] = useState<string | null>(null);
  const lastSeenRef = useRef<string | null>(null);
  const enabled = Boolean(config?.clipboard_watch);

  const checkClipboard = useCallback(async () => {
    if (!enabled) return;
    if (typeof document !== "undefined" && document.visibilityState !== "visible") {
      return;
    }
    try {
      const candidate = await readClipboardUrl();
      if (!candidate || candidate === lastSeenRef.current) return;
      if (candidate === inputUrl.trim()) {
        lastSeenRef.current = candidate;
        return;
      }
      if (
        tasks.some(
          (task) =>
            task.url === candidate &&
            (task.status === "Pending" || task.status === "Downloading")
        )
      ) {
        lastSeenRef.current = candidate;
        return;
      }
      lastSeenRef.current = candidate;
      setDetectedUrl(candidate);
    } catch {
      // Ignore empty or non-URL clipboard contents silently.
    }
  }, [enabled, inputUrl, tasks]);

  useEffect(() => {
    if (!enabled) {
      setDetectedUrl(null);
      return;
    }

    const onFocus = () => {
      void checkClipboard();
    };
    window.addEventListener("focus", onFocus);
    const interval = window.setInterval(() => {
      void checkClipboard();
    }, 3000);

    return () => {
      window.removeEventListener("focus", onFocus);
      window.clearInterval(interval);
    };
  }, [checkClipboard, enabled]);

  if (!enabled || !detectedUrl) return null;

  const isMagnet = detectedUrl.toLowerCase().startsWith("magnet:");
  const platform = isMagnet ? null : detectPlatform(detectedUrl);

  const handleAction = async () => {
    const target = detectedUrl;
    setDetectedUrl(null);
    if (isMagnet) {
      onSelectTab("files");
      await startTorrentDownload(target).catch(() => undefined);
    } else {
      onSelectTab("downloads");
      setInputUrl(target);
      await parseUrl(target);
    }
  };

  return (
    <div
      role="status"
      className="fixed bottom-11 left-1/2 z-40 flex w-[min(92vw,34rem)] -translate-x-1/2 items-center gap-3 rounded-2xl border bg-card px-3.5 py-2.5 shadow-lg"
    >
      <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary">
        {isMagnet ? <Magnet size={16} /> : <ClipboardCheck size={16} />}
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className="text-xs font-medium text-foreground">
            {t("clipboard.detected")}
          </span>
          {platform && (
            <span
              className="rounded px-1.5 py-0.2 text-[10px] font-medium text-white"
              style={{ backgroundColor: platform.color }}
            >
              {platform.name}
            </span>
          )}
        </div>
        <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
          {detectedUrl}
        </p>
      </div>
      <button
        type="button"
        onClick={() => void handleAction()}
        className="inline-flex h-8 shrink-0 items-center gap-1 rounded-lg bg-primary px-3 text-xs font-medium text-primary-foreground transition-colors hover:bg-primary/90"
      >
        <Download size={13} />
        {isMagnet ? t("clipboard.downloadBt") : t("clipboard.parse")}
      </button>
      <button
        type="button"
        onClick={() => setDetectedUrl(null)}
        aria-label={t("clipboard.dismiss")}
        title={t("clipboard.dismiss")}
        className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
      >
        <X size={14} />
      </button>
    </div>
  );
}
