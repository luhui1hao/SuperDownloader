import { useState } from "react";
import { Link, Loader2, Search } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform, isValidUrl } from "@/lib/platform";
import { cn } from "@/lib/utils";

export function UrlInput() {
  const [url, setUrl] = useState("");
  const { parseUrl, isParsing, parseError } = useDownloadStore();

  const platform = url.trim() ? detectPlatform(url.trim()) : null;
  const valid = isValidUrl(url.trim());

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!valid || isParsing) return;
    await parseUrl(url.trim());
  };

  const handlePaste = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (text && isValidUrl(text.trim())) {
        setUrl(text.trim());
        await parseUrl(text.trim());
      }
    } catch {
      // clipboard access denied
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
            onChange={(e) => setUrl(e.target.value)}
            placeholder="粘贴视频/图片链接，支持 YouTube、B站、Instagram、X 等 1800+ 网站..."
            className={cn(
              "w-full rounded-lg border bg-background py-3 pl-10 pr-24 text-sm outline-none transition-all",
              "focus:border-primary focus:ring-2 focus:ring-primary/20",
              "placeholder:text-muted-foreground/60",
              url && !valid && "border-destructive"
            )}
          />
          {platform && valid && (
            <span
              className="absolute right-3 top-1/2 -translate-y-1/2 rounded-md px-2 py-0.5 text-xs font-medium text-white"
              style={{ backgroundColor: platform.color }}
            >
              {platform.icon} {platform.name}
            </span>
          )}
        </div>

        <button
          type="button"
          onClick={handlePaste}
          className="rounded-lg border px-3 py-3 text-sm text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
          title="从剪贴板粘贴"
        >
          粘贴
        </button>

        <button
          type="submit"
          disabled={!valid || isParsing}
          className={cn(
            "flex items-center gap-2 rounded-lg px-5 py-3 text-sm font-medium text-primary-foreground transition-all",
            "bg-primary hover:bg-primary/90",
            "disabled:cursor-not-allowed disabled:opacity-50"
          )}
        >
          {isParsing ? (
            <Loader2 size={16} className="animate-spin" />
          ) : (
            <Search size={16} />
          )}
          {isParsing ? "解析中..." : "解析"}
        </button>
      </form>

      {parseError && (
        <p className="mt-2 text-sm text-destructive">{parseError}</p>
      )}
    </div>
  );
}
