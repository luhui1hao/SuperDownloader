import { useState } from "react";
import { ClipboardPaste, FileKey, Link, Loader2, LogIn } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform, isValidUrl } from "@/lib/platform";
import { readClipboardUrl } from "@/lib/clipboard";
import { cn } from "@/lib/utils";

export function UrlInput() {
  const [url, setUrl] = useState("");
  const [clipboardError, setClipboardError] = useState<string | null>(null);
  const {
    parseUrl,
    isParsing,
    parseError,
    authRequiredUrl,
    clearVideoInfo,
  } = useDownloadStore();

  const platform = url.trim() ? detectPlatform(url.trim()) : null;
  const valid = isValidUrl(url.trim());

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!valid || isParsing) return;
    await parseUrl(url.trim());
  };

  const handlePaste = async () => {
    setClipboardError(null);
    try {
      const value = await readClipboardUrl();
      clearVideoInfo();
      setUrl(value);
      await parseUrl(value);
    } catch (error) {
      setClipboardError(error instanceof Error ? error.message : String(error));
    }
  };

  const handleCookieFile = async () => {
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "Netscape Cookie File", extensions: ["txt"] }],
      });
      if (typeof selected !== "string") return;
      await parseUrl(authRequiredUrl || url.trim(), undefined, selected);
    } catch (error) {
      setClipboardError(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <div className="w-full">
      <form onSubmit={handleSubmit} className="relative flex items-center gap-2">
        <div className="relative flex-1">
          <div className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground">
            <Link size={18} />
          </div>
          <input
            type="text"
            value={url}
            onChange={(event) => {
              setClipboardError(null);
              clearVideoInfo();
              setUrl(event.target.value);
            }}
            placeholder="粘贴视频/图片链接，支持 YouTube、B站、Instagram、X 等 1800+ 网站..."
            className={cn(
              "w-full rounded-lg border bg-background py-3 pl-10 pr-28 text-sm outline-none transition-all",
              "focus:border-primary focus:ring-2 focus:ring-primary/20",
              "placeholder:text-muted-foreground/60",
              url && !valid && "border-destructive"
            )}
          />
          {isParsing ? (
            <Loader2
              size={16}
              className="absolute right-3 top-1/2 -translate-y-1/2 animate-spin text-primary"
            />
          ) : platform && valid ? (
            <span
              className="absolute right-3 top-1/2 -translate-y-1/2 rounded-md px-2 py-0.5 text-xs font-medium text-white"
              style={{ backgroundColor: platform.color }}
            >
              {platform.icon} {platform.name}
            </span>
          ) : null}
        </div>

        <button
          type="button"
          onClick={handlePaste}
          className="flex h-11 w-11 shrink-0 items-center justify-center rounded-lg border text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
          title="从剪贴板粘贴"
          aria-label="从剪贴板粘贴"
        >
          <ClipboardPaste size={18} />
        </button>
      </form>

      {(clipboardError || parseError) && (
        <p className="mt-2 text-sm text-destructive">
          {clipboardError || parseError}
        </p>
      )}
      {authRequiredUrl && (
        <div className="mt-2 flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void parseUrl(authRequiredUrl, "chrome")}
            className="flex h-8 items-center gap-1.5 rounded-md border px-3 text-xs font-medium hover:bg-accent"
          >
            <LogIn size={14} />
            使用 Chrome 登录状态
          </button>
          <button
            type="button"
            onClick={() => void parseUrl(authRequiredUrl, "edge")}
            className="flex h-8 items-center gap-1.5 rounded-md border px-3 text-xs font-medium hover:bg-accent"
          >
            <LogIn size={14} />
            使用 Edge 登录状态
          </button>
          <button
            type="button"
            onClick={() => void parseUrl(authRequiredUrl, "firefox")}
            className="flex h-8 items-center gap-1.5 rounded-md border px-3 text-xs font-medium hover:bg-accent"
          >
            <LogIn size={14} />
            使用 Firefox 登录状态
          </button>
          <button
            type="button"
            onClick={() => void handleCookieFile()}
            className="flex h-8 items-center gap-1.5 rounded-md border px-3 text-xs font-medium hover:bg-accent"
          >
            <FileKey size={14} />
            选择 cookies.txt
          </button>
        </div>
      )}
    </div>
  );
}
