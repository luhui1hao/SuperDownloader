import { useRef, useState } from "react";
import { ArrowRight, ClipboardPaste, FileKey, Link, ListPlus, Loader2, LogIn, X } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform, isValidUrl, supportsChromeSessionBridge } from "@/lib/platform";
import { extractAllUrls, extractFirstUrl, readClipboardUrl, writeClipboardText } from "@/lib/clipboard";
import { useT } from "@/lib/i18n";
import { cn } from "@/lib/utils";

export function UrlInput() {
  const { t } = useT();
  const inputRef = useRef<HTMLInputElement>(null);
  const [clipboardError, setClipboardError] = useState<string | null>(null);
  const [bridgeDirectory, setBridgeDirectory] = useState<string | null>(null);
  const [isConnectingChrome, setIsConnectingChrome] = useState(false);
  const {
    inputUrl: url,
    setInputUrl: setUrl,
    parseUrl,
    isParsing,
    parseError,
    authRequiredUrl,
    clearVideoInfo,
    openBatchImport,
  } = useDownloadStore();

  const trimmedInput = url.trim();
  const extractedUrl = trimmedInput ? extractFirstUrl(trimmedInput) : null;
  const resolvedUrl =
    extractedUrl && isValidUrl(extractedUrl) ? extractedUrl : trimmedInput;
  const platform = resolvedUrl ? detectPlatform(resolvedUrl) : null;
  const valid = isValidUrl(resolvedUrl);
  const supportsChromeBridge = !!authRequiredUrl && supportsChromeSessionBridge(authRequiredUrl);

  const handleConnectChrome = async () => {
    setClipboardError(null);
    setIsConnectingChrome(true);
    try {
      const result = await invoke<{ extension_dir: string }>("setup_chrome_session_bridge");
      setBridgeDirectory(result.extension_dir);
      void writeClipboardText(result.extension_dir).catch(() => undefined);
    } catch (error) {
      setClipboardError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsConnectingChrome(false);
    }
  };

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!valid || isParsing) return;
    if (resolvedUrl !== trimmedInput) {
      setUrl(resolvedUrl);
    }
    await parseUrl(resolvedUrl);
  };

  const handleInputPaste = (event: React.ClipboardEvent<HTMLInputElement>) => {
    const pasted = event.clipboardData.getData("text");
    if (!pasted) return;
    const allUrls = extractAllUrls(pasted);
    if (allUrls.length > 1) {
      event.preventDefault();
      setClipboardError(null);
      openBatchImport(allUrls, "media");
      return;
    }
    if (isValidUrl(pasted.trim())) return;
    const candidate = extractFirstUrl(pasted);
    if (!candidate || !isValidUrl(candidate)) return;
    event.preventDefault();
    setClipboardError(null);
    clearVideoInfo();
    setUrl(candidate);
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

  const handleClear = () => {
    setClipboardError(null);
    clearVideoInfo();
    setUrl("");
    inputRef.current?.focus();
  };

  return (
    <div className="w-full">
      <form
        onSubmit={handleSubmit}
        className={cn(
          "flex items-center gap-1.5 rounded-2xl border border-input bg-card p-1.5 shadow-[0_2px_10px_rgba(31,29,26,0.04)] transition-all",
          "focus-within:border-primary/65 focus-within:ring-2 focus-within:ring-primary/15",
          url && !valid && "border-destructive focus-within:border-destructive focus-within:ring-destructive/15"
        )}
      >
        <div className="relative flex min-w-0 flex-1 items-center">
          <div className="pointer-events-none pl-2.5 text-muted-foreground">
            <Link size={17} />
          </div>
          <input
            ref={inputRef}
            type="text"
            value={url}
            onPaste={handleInputPaste}
            onChange={(event) => {
              setClipboardError(null);
              clearVideoInfo();
              setUrl(event.target.value);
            }}
            placeholder={t("url.placeholder")}
            className="w-full min-w-0 bg-transparent py-2.5 pl-2.5 pr-2 text-sm text-foreground outline-none placeholder:text-muted-foreground/70"
          />
          {platform && valid && !isParsing && (
            <span
              className="mr-1 shrink-0 rounded-lg px-2 py-0.5 text-xs font-medium text-white"
              style={{ backgroundColor: platform.color }}
            >
              {platform.icon} {platform.name}
            </span>
          )}
          {url && (
            <button
              type="button"
              onClick={handleClear}
              className="mr-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
              title="清除内容"
              aria-label="清除内容"
            >
              <X size={15} />
            </button>
          )}
        </div>

        <button
          type="button"
          onClick={() => openBatchImport(resolvedUrl && valid ? [resolvedUrl] : [], "media")}
          className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          title={t("url.batchImport")}
          aria-label={t("url.batchImport")}
        >
          <ListPlus size={17} />
        </button>

        <button
          type="button"
          onClick={handlePaste}
          className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          title={t("url.paste")}
          aria-label={t("url.paste")}
        >
          <ClipboardPaste size={17} />
        </button>

        <button
          type="submit"
          disabled={!valid || isParsing}
          className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] bg-primary text-primary-foreground transition-colors hover:bg-primary/90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:cursor-not-allowed disabled:bg-secondary disabled:text-muted-foreground/50"
          title={t("url.parse")}
          aria-label={t("url.parse")}
        >
          {isParsing ? <Loader2 size={16} className="animate-spin" /> : <ArrowRight size={17} />}
        </button>
      </form>

      {(clipboardError || parseError) && (
        <p className="mt-2.5 px-1 text-sm text-destructive">
          {clipboardError || parseError}
        </p>
      )}
      {authRequiredUrl && (
        <div className="mt-2.5 flex flex-wrap gap-2">
          {supportsChromeBridge && (
            <button
              type="button"
              onClick={() => void handleConnectChrome()}
              disabled={isConnectingChrome}
              className="flex h-8 items-center gap-1.5 rounded-lg border bg-card px-3 text-xs font-medium transition-colors hover:bg-secondary disabled:opacity-50"
            >
              {isConnectingChrome ? <Loader2 size={14} className="animate-spin" /> : <LogIn size={14} />}
              连接 Chrome
            </button>
          )}
          <button
            type="button"
            onClick={() => void parseUrl(authRequiredUrl, "chrome")}
            className="flex h-8 items-center gap-1.5 rounded-lg border bg-card px-3 text-xs font-medium transition-colors hover:bg-secondary"
          >
            <LogIn size={14} />
            使用 Chrome 登录状态
          </button>
          <button
            type="button"
            onClick={() => void parseUrl(authRequiredUrl, "edge")}
            className="flex h-8 items-center gap-1.5 rounded-lg border bg-card px-3 text-xs font-medium transition-colors hover:bg-secondary"
          >
            <LogIn size={14} />
            使用 Edge 登录状态
          </button>
          <button
            type="button"
            onClick={() => void parseUrl(authRequiredUrl, "firefox")}
            className="flex h-8 items-center gap-1.5 rounded-lg border bg-card px-3 text-xs font-medium transition-colors hover:bg-secondary"
          >
            <LogIn size={14} />
            使用 Firefox 登录状态
          </button>
          <button
            type="button"
            onClick={() => void handleCookieFile()}
            className="flex h-8 items-center gap-1.5 rounded-lg border bg-card px-3 text-xs font-medium transition-colors hover:bg-secondary"
          >
            <FileKey size={14} />
            选择 cookies.txt
          </button>
        </div>
      )}
      {supportsChromeBridge && bridgeDirectory && (
        <p className="mt-2 break-all text-xs text-muted-foreground">
          在已打开的 Chrome 扩展页面开启“开发者模式”后，直接将文件管理器中选中的{" "}
          <code>browser-extension</code> 文件夹拖入扩展页即可（目录路径已自动复制：{bridgeDirectory}
          ）。如已安装此扩展，请点击重新加载。完成后保持网站已登录，点击“使用 Chrome 登录状态”重试。
        </p>
      )}
    </div>
  );
}
