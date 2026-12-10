import { useEffect, useState } from "react";
import {
  AlertTriangle,
  ClipboardPaste,
  Link,
  Loader2,
  Plus,
  RefreshCw,
  Rss,
  Trash2,
} from "lucide-react";
import { readClipboardUrl } from "@/lib/clipboard";
import { useT } from "@/lib/i18n";
import { detectPlatform, isValidUrl } from "@/lib/platform";
import { useDownloadStore } from "@/stores/downloadStore";
import { useConfirmation } from "./ConfirmationDialog";
import { cn } from "@/lib/utils";

function formatRelativeTime(timestampMs: number | null, neverLabel: string): string {
  if (!timestampMs) return neverLabel;
  const diffSec = Math.max(0, Math.floor((Date.now() - timestampMs) / 1000));
  if (diffSec < 60) return "刚刚";
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)} 分钟前`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)} 小时前`;
  return new Date(timestampMs).toLocaleDateString();
}

export function Subscriptions() {
  const { t } = useT();
  const {
    subscriptions,
    loadSubscriptions,
    addSubscription,
    removeSubscription,
    toggleSubscription,
    checkSubscription,
    checkAllSubscriptions,
  } = useDownloadStore();
  const { confirmAction, confirmationDialog } = useConfirmation();

  const [url, setUrl] = useState("");
  const [intervalMinutes, setIntervalMinutes] = useState(60);
  const [initialCount, setInitialCount] = useState(0);
  const [isLiveMonitor, setIsLiveMonitor] = useState(false);
  const [isAdding, setIsAdding] = useState(false);
  const [checkingAll, setCheckingAll] = useState(false);
  const [checkingId, setCheckingId] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<{ kind: "info" | "error"; text: string } | null>(null);

  useEffect(() => {
    void loadSubscriptions();
  }, [loadSubscriptions]);

  const trimmed = url.trim();
  const valid = isValidUrl(trimmed);

  const handlePaste = async () => {
    setFeedback(null);
    try {
      setUrl(await readClipboardUrl());
    } catch (error) {
      setFeedback({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    }
  };

  const handleAdd = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!valid || isAdding) return;
    setIsAdding(true);
    setFeedback(null);
    try {
      const created = await addSubscription(
        trimmed,
        intervalMinutes,
        initialCount,
        undefined,
        isLiveMonitor
      );
      setUrl("");
      setFeedback({
        kind: "info",
        text: isLiveMonitor
          ? `已添加直播蹲守「${created.title}」（开播后将自动录制并封装 MP4）`
          : `已订阅「${created.title}」（已追踪 ${created.seen_ids.length} 条记录）`,
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setIsAdding(false);
    }
  };

  const handleCheckOne = async (id: string) => {
    if (checkingId || checkingAll) return;
    setCheckingId(id);
    setFeedback(null);
    try {
      const result = await checkSubscription(id);
      if (result.error) {
        setFeedback({ kind: "error", text: `${result.title}: ${result.error}` });
      } else {
        setFeedback({
          kind: "info",
          text:
            result.new_items_queued > 0
              ? `「${result.title}」发现 ${result.new_items_queued} 个新内容，已加入下载队列`
              : `「${result.title}」暂无新更新`,
        });
      }
    } catch (error) {
      setFeedback({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setCheckingId(null);
    }
  };

  const handleCheckAll = async () => {
    if (checkingAll || subscriptions.length === 0) return;
    setCheckingAll(true);
    setFeedback(null);
    try {
      const results = await checkAllSubscriptions();
      const totalNew = results.reduce((sum, item) => sum + item.new_items_queued, 0);
      const errors = results.filter((item) => item.error).length;
      setFeedback({
        kind: errors > 0 && totalNew === 0 ? "error" : "info",
        text:
          totalNew > 0
            ? `检查完成：共发现 ${totalNew} 个新内容已自动入队${errors > 0 ? `（${errors} 个订阅检查失败）` : ""}`
            : errors > 0
              ? `检查完成：${errors} 个订阅检查失败`
              : "全部订阅均为最新状态",
      });
    } finally {
      setCheckingAll(false);
    }
  };

  return (
    <div className="space-y-4">
      <form onSubmit={handleAdd} className="rounded-2xl border bg-card p-4">
        <div className="flex items-center gap-2 text-sm font-medium text-foreground">
          <Rss size={16} className="text-primary" />
          {t("subs.title")}
        </div>
        <p className="mt-1 text-xs text-muted-foreground">{t("subs.subtitle")}</p>

        <div className="mt-3 flex items-center gap-2">
          <div className="relative min-w-0 flex-1">
            <Link
              size={15}
              className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground"
            />
            <input
              type="text"
              value={url}
              onChange={(event) => {
                setUrl(event.target.value);
                setFeedback(null);
              }}
              placeholder={t("subs.urlPlaceholder")}
              className="h-10 w-full rounded-xl border border-input bg-background/60 pl-9 pr-3 text-sm outline-none transition-colors focus:border-primary/65 focus:bg-card focus:ring-2 focus:ring-primary/15"
            />
          </div>
          <button
            type="button"
            onClick={() => void handlePaste()}
            title={t("url.paste")}
            aria-label={t("url.paste")}
            className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border bg-background/60 text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
          >
            <ClipboardPaste size={16} />
          </button>
          <button
            type="submit"
            disabled={!valid || isAdding}
            className="inline-flex h-10 shrink-0 items-center gap-1.5 rounded-xl bg-primary px-4 text-xs font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:cursor-not-allowed disabled:opacity-50"
          >
            {isAdding ? <Loader2 size={14} className="animate-spin" /> : <Plus size={14} />}
            {isAdding ? t("subs.adding") : t("subs.add")}
          </button>
        </div>

        <div className="mt-3 flex flex-wrap items-center gap-4 text-xs">
          <label className="flex items-center gap-2 text-muted-foreground">
            <span>{t("subs.interval")}</span>
            <select
              value={intervalMinutes}
              onChange={(event) => setIntervalMinutes(Number(event.target.value))}
              className="h-7 rounded-lg border bg-background px-2 text-xs text-foreground outline-none focus:border-primary"
            >
              <option value={30}>{t("subs.interval30")}</option>
              <option value={60}>{t("subs.interval60")}</option>
              <option value={360}>{t("subs.interval360")}</option>
              <option value={1440}>{t("subs.interval1440")}</option>
              <option value={0}>{t("subs.interval0")}</option>
            </select>
          </label>

          <label className="flex items-center gap-2 text-muted-foreground">
            <span>{t("subs.initial")}</span>
            <select
              value={initialCount}
              onChange={(event) => setInitialCount(Number(event.target.value))}
              className="h-7 rounded-lg border bg-background px-2 text-xs text-foreground outline-none focus:border-primary"
            >
              <option value={0}>{t("subs.initialTrackOnly")}</option>
              <option value={1}>{t("subs.initialLatest1")}</option>
              <option value={3}>{t("subs.initialLatest3")}</option>
            </select>
          </label>

          <label className="inline-flex cursor-pointer items-center gap-1.5 text-muted-foreground">
            <input
              type="checkbox"
              checked={isLiveMonitor}
              onChange={(event) => setIsLiveMonitor(event.target.checked)}
              className="rounded border-input accent-primary"
            />
            <span>直播开播自动录播</span>
          </label>
        </div>

        {feedback && (
          <p
            role="status"
            className={cn(
              "mt-2.5 text-xs",
              feedback.kind === "error" ? "text-destructive" : "text-success"
            )}
          >
            {feedback.text}
          </p>
        )}
      </form>

      {subscriptions.length === 0 ? (
        <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-border/90 bg-card/50 px-6 py-14 text-center">
          <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl bg-secondary text-muted-foreground">
            <Rss size={22} strokeWidth={1.6} />
          </div>
          <p className="font-editorial text-base font-medium text-foreground">
            {t("subs.emptyTitle")}
          </p>
          <p className="mt-1.5 max-w-sm text-xs leading-relaxed text-muted-foreground">
            {t("subs.emptySubtitle")}
          </p>
        </div>
      ) : (
        <div className="space-y-2.5">
          <div className="flex items-center justify-between px-1">
            <h2 className="text-sm font-medium text-muted-foreground">
              {t("subs.title")} ({subscriptions.length})
            </h2>
            <button
              type="button"
              onClick={() => void handleCheckAll()}
              disabled={checkingAll || checkingId !== null}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-card px-3 text-xs font-medium text-foreground transition-colors hover:bg-secondary disabled:opacity-50"
            >
              <RefreshCw size={13} className={cn(checkingAll && "animate-spin")} />
              {checkingAll ? t("subs.checking") : t("subs.checkAll")}
            </button>
          </div>

          {subscriptions.map((sub) => {
            const platform = detectPlatform(sub.url);
            const isBusy = checkingAll || checkingId === sub.id;
            return (
              <div
                key={sub.id}
                className="flex flex-wrap items-center gap-3 rounded-2xl border bg-card p-3.5 sm:flex-nowrap"
              >
                {sub.thumbnail ? (
                  <img
                    src={sub.thumbnail}
                    alt=""
                    referrerPolicy="no-referrer"
                    className="h-12 w-20 shrink-0 rounded-lg object-cover"
                  />
                ) : (
                  <div
                    className="flex h-12 w-20 shrink-0 items-center justify-center rounded-lg text-lg"
                    style={{ backgroundColor: platform.color + "20" }}
                  >
                    {platform.icon}
                  </div>
                )}

                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span
                      className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium text-white"
                      style={{ backgroundColor: platform.color }}
                    >
                      {platform.name}
                    </span>
                    <p className="truncate text-sm font-medium text-foreground">
                      {sub.title}
                    </p>
                  </div>
                  <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-muted-foreground">
                    <span>
                      {t("subs.lastChecked")}：
                      {formatRelativeTime(sub.last_checked_at, t("subs.neverChecked"))}
                    </span>
                    <span>{t("subs.tracking", { count: sub.seen_ids.length })}</span>
                    <span>{t("subs.downloaded", { count: sub.total_downloaded })}</span>
                  </div>
                  {sub.last_error && (
                    <p className="mt-1 flex items-center gap-1 text-xs text-destructive">
                      <AlertTriangle size={12} className="shrink-0" />
                      <span className="truncate" title={sub.last_error}>
                        {sub.last_error}
                      </span>
                    </p>
                  )}
                </div>

                <div className="flex shrink-0 items-center gap-1.5">
                  <button
                    type="button"
                    role="switch"
                    aria-checked={sub.enabled}
                    aria-label={sub.enabled ? "已启用自动检查" : "已暂停自动检查"}
                    onClick={() => void toggleSubscription(sub.id, !sub.enabled)}
                    className={cn(
                      "relative inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full border-2 border-transparent transition-colors",
                      sub.enabled ? "bg-primary" : "bg-muted-foreground/30"
                    )}
                  >
                    <span
                      className={cn(
                        "pointer-events-none block h-4 w-4 rounded-full bg-card shadow-xs transition-transform",
                        sub.enabled ? "translate-x-4" : "translate-x-0"
                      )}
                    />
                  </button>

                  <button
                    type="button"
                    onClick={() => void handleCheckOne(sub.id)}
                    disabled={isBusy}
                    title={t("subs.checkNow")}
                    aria-label={t("subs.checkNow")}
                    className="flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-40"
                  >
                    <RefreshCw size={14} className={cn(isBusy && "animate-spin")} />
                  </button>

                  <button
                    type="button"
                    onClick={() =>
                      confirmAction({
                        title: t("subs.removeTitle"),
                        description: t("subs.removeDesc", { title: sub.title }),
                        confirmLabel: t("subs.removeConfirm"),
                        onConfirm: () => void removeSubscription(sub.id),
                      })
                    }
                    title={t("subs.removeConfirm")}
                    aria-label={t("subs.removeConfirm")}
                    className="flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-destructive/10 hover:text-destructive"
                  >
                    <Trash2 size={14} />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {confirmationDialog}
    </div>
  );
}
