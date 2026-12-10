import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  Copy,
  ExternalLink,
  Puzzle,
  QrCode,
  RefreshCw,
  ShieldCheck,
  Smartphone,
  StopCircle,
} from "lucide-react";
import { writeClipboardText } from "@/lib/clipboard";
import { cn } from "@/lib/utils";

interface MobileSyncSiteStatus {
  platform: string;
  displayName: string;
  loginUrl: string;
  ready: boolean;
  cookieCount: number;
  updatedAt?: number;
}

interface MobileSyncOverview {
  sites: MobileSyncSiteStatus[];
  lanIps: string[];
}

interface MobileSyncSessionInfo {
  sessionId: string;
  host: string;
  port: number;
  availableHosts: string[];
  syncUrl: string;
  qrSvg: string;
  platforms: string[];
  cookieCount: number;
  expiresAt: number;
  ttlSeconds: number;
}

interface MobileSyncStatusEvent {
  sessionId: string;
  status: "completed" | "expired";
  platforms: string[];
  cookieCount: number;
}

const PLATFORM_LABELS: Record<string, string> = {
  bilibili: "B站",
  youtube: "YouTube",
  douyin: "抖音",
  xiaohongshu: "小红书",
  twitter: "X",
  instagram: "Instagram",
  threads: "Threads",
  weibo: "微博",
  tiktok: "TikTok",
  kuaishou: "快手",
  pinterest: "Pinterest",
  reddit: "Reddit",
};

interface MobileCookieSyncCardProps {
  onOpenExtensionSettings?: () => void;
}

function formatCountdown(seconds: number): string {
  const clamped = Math.max(0, Math.floor(seconds));
  const mins = Math.floor(clamped / 60);
  const secs = clamped % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

export function MobileCookieSyncCard({
  onOpenExtensionSettings,
}: MobileCookieSyncCardProps = {}) {
  const [overview, setOverview] = useState<MobileSyncOverview | null>(null);
  const [loadingOverview, setLoadingOverview] = useState(false);
  const [selectedPlatforms, setSelectedPlatforms] = useState<string[]>([]);
  const [session, setSession] = useState<MobileSyncSessionInfo | null>(null);
  const [starting, setStarting] = useState(false);
  const [switchingHost, setSwitchingHost] = useState(false);
  const [remainingSeconds, setRemainingSeconds] = useState(0);
  const [copiedLink, setCopiedLink] = useState(false);
  const [statusNotice, setStatusNotice] = useState<{
    kind: "success" | "error" | "info";
    text: string;
  } | null>(null);

  const loadOverview = useCallback(async () => {
    setLoadingOverview(true);
    try {
      const data = await invoke<MobileSyncOverview>("get_mobile_cookie_sync_overview");
      setOverview(data);
      const readyKeys = data.sites.filter((site) => site.ready).map((site) => site.platform);
      setSelectedPlatforms((prev) => {
        const kept = prev.filter((item) => readyKeys.includes(item));
        return kept.length > 0 ? kept : readyKeys;
      });
    } catch (error) {
      setStatusNotice({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setLoadingOverview(false);
    }
  }, []);

  useEffect(() => {
    void loadOverview();
  }, [loadOverview]);

  // Stop any ephemeral LAN listener when leaving Settings.
  useEffect(() => {
    return () => {
      void invoke("stop_mobile_cookie_sync").catch(() => {});
    };
  }, []);

  // Listen for completion / expiration events from the Rust sync server.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void listen<MobileSyncStatusEvent>("mobile-cookie-sync-status", (event) => {
      const payload = event.payload;
      setSession((current) => {
        if (!current || current.sessionId !== payload.sessionId) {
          return current;
        }
        if (payload.status === "completed") {
          const names = payload.platforms
            .map((key) => PLATFORM_LABELS[key] ?? key)
            .join("、");
          setStatusNotice({
            kind: "success",
            text: `已成功同步 ${names}（共 ${payload.cookieCount} 条 Cookie）到手机，一次性通道已自动关闭。`,
          });
        } else if (payload.status === "expired") {
          setStatusNotice({
            kind: "info",
            text: "同步二维码已过期并自动关闭，如需继续请重新生成。",
          });
        }
        return null;
      });
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  // Countdown ticker while a QR session is active.
  useEffect(() => {
    if (!session) {
      setRemainingSeconds(0);
      return;
    }
    const updateRemaining = () => {
      const left = Math.max(0, session.expiresAt - Math.floor(Date.now() / 1000));
      setRemainingSeconds(left);
    };
    updateRemaining();
    const timer = window.setInterval(updateRemaining, 1000);
    return () => window.clearInterval(timer);
  }, [session]);

  const readySites = useMemo(
    () => (overview?.sites ?? []).filter((site) => site.ready),
    [overview]
  );

  const unreadySites = useMemo(
    () => (overview?.sites ?? []).filter((site) => !site.ready),
    [overview]
  );

  const qrImageSrc = useMemo(() => {
    if (!session?.qrSvg) return null;
    return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(session.qrSvg)}`;
  }, [session?.qrSvg]);

  const togglePlatform = (platform: string) => {
    setSelectedPlatforms((prev) =>
      prev.includes(platform) ? prev.filter((item) => item !== platform) : [...prev, platform]
    );
  };

  const handleOpenPlatformLogin = async (site: MobileSyncSiteStatus) => {
    try {
      await invoke("open_mobile_cookie_sync_login", { platform: site.platform });
      setStatusNotice({
        kind: "info",
        text: `已在浏览器打开 ${site.displayName}。请在已连接 SuperDownloader 扩展的 Chrome / Edge 中完成登录，扩展会自动同步会话，随后点右上角「刷新」即可。`,
      });
    } catch (error) {
      setStatusNotice({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    }
  };

  const handleStartSync = async () => {
    if (selectedPlatforms.length === 0) {
      setStatusNotice({
        kind: "error",
        text: "请至少选择一个已就绪的平台进行同步。",
      });
      return;
    }
    setStarting(true);
    setStatusNotice(null);
    setCopiedLink(false);
    try {
      const info = await invoke<MobileSyncSessionInfo>("start_mobile_cookie_sync", {
        platforms: selectedPlatforms,
        host: session?.host ?? null,
      });
      setSession(info);
    } catch (error) {
      setStatusNotice({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setStarting(false);
    }
  };

  const handleStopSync = async () => {
    try {
      await invoke("stop_mobile_cookie_sync");
    } catch {
      // ignore
    }
    setSession(null);
    setCopiedLink(false);
  };

  const handleSwitchHost = async (nextHost: string) => {
    if (!session || nextHost === session.host) return;
    setSwitchingHost(true);
    setCopiedLink(false);
    try {
      const updated = await invoke<MobileSyncSessionInfo>("switch_mobile_cookie_sync_host", {
        host: nextHost,
      });
      setSession(updated);
    } catch (error) {
      setStatusNotice({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setSwitchingHost(false);
    }
  };

  const handleCopyLink = async () => {
    if (!session) return;
    try {
      await writeClipboardText(session.syncUrl);
      setCopiedLink(true);
      window.setTimeout(() => setCopiedLink(false), 2000);
    } catch {
      setStatusNotice({
        kind: "error",
        text: "复制同步链接失败，请手动重试。",
      });
    }
  };

  return (
    <div className="space-y-3.5 p-4">
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-3">
          <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
            <Smartphone size={16} />
          </div>
          <div className="min-w-0">
            <p className="text-sm font-medium text-foreground">
              扫码同步登录态到手机（iOS / Android）
            </p>
            <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
              将桌面浏览器已同步的平台会话通过局域网一次性加密通道直接导入手机端，无需在手机网页重复输密码或验证码。
            </p>
          </div>
        </div>

        <button
          type="button"
          onClick={() => void loadOverview()}
          disabled={loadingOverview}
          title="刷新本地会话状态"
          className="inline-flex h-8 shrink-0 items-center gap-1 rounded-lg border bg-background px-2.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-50"
        >
          <RefreshCw size={13} className={cn(loadingOverview && "animate-spin")} />
          刷新
        </button>
      </div>

      {/* Site readiness chips */}
      <div className="flex flex-wrap gap-2">
        {(overview?.sites ?? []).map((site) => {
          const checked = selectedPlatforms.includes(site.platform);
          return (
            <button
              key={site.platform}
              type="button"
              title={
                site.ready
                  ? `点击${checked ? "取消勾选" : "勾选"}同步 ${site.displayName}（已同步 ${site.cookieCount} 条 Cookie）`
                  : `点击打开 ${site.displayName} 网页登录，登录并经浏览器扩展同步后点「刷新」即可`
              }
              onClick={() =>
                site.ready ? togglePlatform(site.platform) : void handleOpenPlatformLogin(site)
              }
              className={cn(
                "inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-medium transition-colors",
                !site.ready &&
                  "border-dashed border-border/80 bg-muted/35 text-muted-foreground hover:border-primary/40 hover:bg-accent/60 hover:text-foreground",
                site.ready && checked && "border-primary bg-primary/10 text-primary",
                site.ready && !checked && "border-border bg-background text-foreground hover:bg-accent"
              )}
            >
              <span
                className={cn(
                  "h-1.5 w-1.5 rounded-full",
                  !site.ready ? "bg-muted-foreground/40" : checked ? "bg-primary" : "bg-emerald-500"
                )}
              />
              <span>{site.displayName}</span>
              <span className="inline-flex items-center gap-1 text-[11px] opacity-75">
                {site.ready ? (
                  `${site.cookieCount} 条`
                ) : (
                  <>
                    未同步
                    <ExternalLink size={10} className="opacity-70" />
                  </>
                )}
              </span>
            </button>
          );
        })}
      </div>

      {overview && unreadySites.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/30 px-3 py-2 text-xs leading-relaxed text-muted-foreground">
          <span>
            {readySites.length === 0
              ? "暂未检测到桌面端已登录会话。请先连接 Chrome / Edge 扩展，再点击上方任意平台去浏览器登录，最后点右上角「刷新」。"
              : "未同步的平台：点击对应标签打开网页登录（需使用已连接扩展的 Chrome / Edge），登录或更新扩展后点右上角「刷新」即可。"}
          </span>
          {onOpenExtensionSettings && (
            <button
              type="button"
              onClick={onOpenExtensionSettings}
              className="inline-flex shrink-0 items-center gap-1 font-medium text-primary hover:underline"
            >
              <Puzzle size={12} />
              前往配置浏览器扩展
            </button>
          )}
        </div>
      )}

      {/* Action buttons */}
      {!session && (
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void handleStartSync()}
            disabled={starting || selectedPlatforms.length === 0}
            className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-primary px-3.5 text-xs font-medium text-primary-foreground transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-45"
          >
            <QrCode size={14} />
            {starting
              ? "正在生成加密二维码..."
              : `生成同步二维码${selectedPlatforms.length > 0 ? ` (${selectedPlatforms.length} 个平台)` : ""}`}
          </button>
        </div>
      )}

      {/* Active QR session card */}
      {session && qrImageSrc && (
        <div className="rounded-xl border bg-muted/30 p-4">
          <div className="flex flex-col gap-4 sm:flex-row sm:items-center">
            <div className="mx-auto shrink-0 rounded-xl border bg-white p-2.5 shadow-xs sm:mx-0">
              <img
                src={qrImageSrc}
                alt="手机扫码同步 Cookie 二维码"
                className="h-44 w-44 block"
              />
            </div>

            <div className="min-w-0 flex-1 space-y-2.5">
              <div className="flex flex-wrap items-center gap-2">
                <span className="inline-flex items-center gap-1 rounded-full bg-primary/10 px-2.5 py-0.5 text-[11px] font-medium text-primary">
                  <ShieldCheck size={12} />
                  AES-256-GCM 端到端加密
                </span>
                <span className="rounded-full bg-muted px-2.5 py-0.5 font-mono text-[11px] font-medium text-muted-foreground">
                  剩余 {formatCountdown(remainingSeconds)}
                </span>
              </div>

              <p className="text-xs leading-relaxed text-foreground">
                在手机端打开 <strong>SuperDownloader → 设置 → 扫码同步桌面登录态</strong>（或直接使用系统相机扫码），确保手机与电脑处于同一 Wi-Fi 局域网。
              </p>

              <p className="text-[11px] text-muted-foreground">
                本次将同步：
                {session.platforms.map((key) => PLATFORM_LABELS[key] ?? key).join("、")}
                （共 {session.cookieCount} 条 Cookie，扫码一次后自动失效）
              </p>

              {session.availableHosts.length > 1 && (
                <div className="flex flex-wrap items-center gap-2 text-xs">
                  <span className="text-muted-foreground">局域网 IP：</span>
                  <select
                    value={session.host}
                    disabled={switchingHost}
                    onChange={(event) => void handleSwitchHost(event.target.value)}
                    className="h-7 rounded-md border bg-background px-2 font-mono text-[11px] text-foreground outline-none focus:border-primary"
                  >
                    {session.availableHosts.map((ip) => (
                      <option key={ip} value={ip}>
                        {ip}
                      </option>
                    ))}
                  </select>
                </div>
              )}

              <div className="flex flex-wrap items-center gap-2 pt-0.5">
                <button
                  type="button"
                  onClick={() => void handleCopyLink()}
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-background px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-accent"
                >
                  {copiedLink ? <Check size={13} /> : <Copy size={13} />}
                  {copiedLink ? "已复制同步链接" : "复制同步链接"}
                </button>
                <button
                  type="button"
                  onClick={() => void handleStartSync()}
                  disabled={starting}
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-background px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-accent disabled:opacity-50"
                >
                  <RefreshCw size={13} />
                  刷新二维码
                </button>
                <button
                  type="button"
                  onClick={() => void handleStopSync()}
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-destructive/30 bg-background px-2.5 text-xs font-medium text-destructive transition-colors hover:bg-destructive/10"
                >
                  <StopCircle size={13} />
                  停止
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {statusNotice && (
        <div
          className={cn(
            "flex items-start gap-2 rounded-lg border px-3 py-2 text-xs leading-relaxed",
            statusNotice.kind === "success" && "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
            statusNotice.kind === "error" && "border-destructive/30 bg-destructive/10 text-destructive",
            statusNotice.kind === "info" && "border-border bg-muted/50 text-muted-foreground"
          )}
        >
          {statusNotice.kind === "success" ? (
            <CheckCircle2 size={14} className="mt-0.5 shrink-0" />
          ) : (
            <AlertCircle size={14} className="mt-0.5 shrink-0" />
          )}
          <span>{statusNotice.text}</span>
        </div>
      )}
    </div>
  );
}
