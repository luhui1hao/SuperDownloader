import { useId, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  ClipboardPaste,
  ExternalLink,
  FileDown,
  FileIcon,
  FileUp,
  FolderOpen,
  Link,
  ListPlus,
  Loader2,
  Pause,
  Play,
  RotateCcw,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { extractAllUrls, readClipboardUrl } from "@/lib/clipboard";
import { findDuplicateCompletedTask } from "@/lib/duplicateCheck";
import { formatBytes, cn } from "@/lib/utils";
import { isDownloadSourceUrl } from "@/lib/platform";
import { DownloadTask, useDownloadStore } from "@/stores/downloadStore";
import { useTaskLinkContextMenu } from "./TaskLinkContextMenu";
import { ClearInvalidRecordsButton } from "./ClearInvalidRecordsButton";
import { DownloadDetails, DownloadDetailsButton } from "./DownloadDetails";
import { TaskDiagnosticsButton, TaskDiagnosticsPanel } from "./TaskDiagnostics";
import { useConfirmation } from "./ConfirmationDialog";
import { useT } from "@/lib/i18n";

type ActionName = "open" | "reveal" | "pause" | "resume" | "cancel" | "retry" | "remove";

const STATUS_LABELS: Record<DownloadTask["status"], string> = {
  Pending: "等待中",
  Downloading: "下载中",
  Paused: "已暂停",
  Completed: "已完成",
  Failed: "失败",
  Cancelled: "已取消",
};

const STATUS_STYLES: Record<DownloadTask["status"], string> = {
  Pending: "bg-muted text-muted-foreground",
  Downloading: "bg-primary/10 text-primary",
  Paused: "bg-warning/10 text-warning",
  Completed: "bg-success/10 text-success",
  Failed: "bg-destructive/10 text-destructive",
  Cancelled: "bg-muted text-muted-foreground",
};

function StatusIcon({ status }: { status: DownloadTask["status"] }) {
  const iconMap: Record<DownloadTask["status"], ReactNode> = {
    Pending: <Loader2 size={15} className="text-muted-foreground" />,
    Downloading: <Loader2 size={15} className="animate-spin text-primary" />,
    Paused: <Pause size={14} className="text-warning" />,
    Completed: <CheckCircle2 size={15} className="text-success" />,
    Failed: <XCircle size={15} className="text-destructive" />,
    Cancelled: <X size={15} className="text-muted-foreground" />,
  };
  return <span className="flex h-4 w-4 shrink-0 items-center justify-center">{iconMap[status]}</span>;
}

function ActionButton({
  label,
  loading,
  disabled,
  destructive,
  onClick,
  children,
}: {
  label: string;
  loading?: boolean;
  disabled?: boolean;
  destructive?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      disabled={disabled || loading}
      onClick={onClick}
      className={cn(
        "flex h-8 w-8 shrink-0 items-center justify-center rounded-md text-muted-foreground transition-colors",
        destructive
          ? "hover:bg-destructive/10 hover:text-destructive"
          : "hover:bg-accent hover:text-foreground",
        "disabled:cursor-not-allowed disabled:opacity-35"
      )}
    >
      {loading ? <Loader2 size={14} className="animate-spin" /> : children}
    </button>
  );
}

function FileTaskItem({ task }: { task: DownloadTask }) {
  const {
    pauseFileDownload,
    resumeFileDownload,
    cancelFileDownload,
    pauseTorrentDownload,
    resumeTorrentDownload,
    cancelTorrentDownload,
    retryDownload,
    openDownload,
    revealDownload,
    removeTask,
  } = useDownloadStore();
  const [pendingAction, setPendingAction] = useState<ActionName | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [detailsExpanded, setDetailsExpanded] = useState(false);
  const [diagExpanded, setDiagExpanded] = useState(false);
  const detailsId = useId();
  const diagId = useId();
  const { confirmAction, confirmationDialog } = useConfirmation();
  const { onContextMenu, contextMenu } = useTaskLinkContextMenu(task.url);
  const isTorrent = task.task_type === "Torrent";
  const isActive = task.status === "Pending" || task.status === "Downloading";
  const isTerminal =
    task.status === "Completed" || task.status === "Failed" || task.status === "Cancelled";
  const knownSize = task.total_bytes > 0;
  const loaded = task.downloaded_bytes > 0;
  const transferLanes = task.task_type === "File" && task.status === "Downloading"
    ? task.transfer_lanes
    : undefined;
  const progress = knownSize
    ? Math.min(100, Math.max(0, task.progress))
    : task.progress;

  const runAction = async (name: ActionName, action: () => Promise<void>) => {
    if (pendingAction) return;
    setPendingAction(name);
    setActionError(null);
    try {
      await action();
    } catch (error) {
      setActionError(error instanceof Error ? error.message : String(error));
    } finally {
      setPendingAction(null);
    }
  };

  const confirmCancel = () => confirmAction({
    title: isTorrent ? "取消 BT 任务？" : "取消下载并删除未完成的数据？",
    description: isTorrent
      ? `将停止“${task.title}”的 BT 下载，已下载的数据会保留。`
      : `将停止下载“${task.title}”并删除本次下载的临时文件。`,
    confirmLabel: isTorrent ? "取消 BT 任务" : "取消并删除",
    onConfirm: () => void runAction("cancel", () =>
      isTorrent ? cancelTorrentDownload(task.id) : cancelFileDownload(task.id)),
  });

  return (
    <article
      onContextMenu={onContextMenu}
      className="group border-b py-3 last:border-b-0"
    >
      <div className="flex flex-wrap items-start gap-3 sm:flex-nowrap">
        <div className="mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-secondary text-primary">
          <FileIcon size={19} strokeWidth={1.7} />
        </div>

        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 items-center gap-2">
            <StatusIcon status={task.status} />
            <p className="truncate text-sm font-medium" title={task.title}>
              {task.title}
            </p>
            {isTorrent && <span className="shrink-0 text-xs font-medium text-primary">BT</span>}
            <span className={cn("shrink-0 rounded-full px-2 py-0.5 text-xs font-medium", STATUS_STYLES[task.status])}>
              {STATUS_LABELS[task.status]}
            </span>
          </div>

          <p className="mt-1 truncate text-xs text-muted-foreground" title={task.url}>
            {task.url}
          </p>

          {(isActive || task.status === "Paused") && (
            <div className="mt-2">
              <div className="relative h-1.5 overflow-hidden rounded-full bg-secondary">
                {knownSize ? (
                  <div className="h-full rounded-full bg-primary transition-[width] duration-300 motion-reduce:transition-none" style={{ width: `${progress}%` }} />
                ) : (
                  <div className="download-progress-indeterminate absolute inset-y-0 w-1/3 rounded-full bg-primary motion-reduce:animate-none" />
                )}
              </div>
              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-muted-foreground tabular-nums">
                {task.task_type === "File" && (
                  <span
                    aria-live="polite"
                    className={cn(
                      !transferLanes && "sr-only",
                      (transferLanes ?? 0) > 1 && "font-medium text-primary",
                    )}
                  >
                    {transferLanes === 1
                      ? "单路下载"
                      : transferLanes && `多线程 · 最多 ${transferLanes}\u00a0路`}
                  </span>
                )}
                <span>
                  {knownSize
                    ? `${formatBytes(task.downloaded_bytes)} / ${formatBytes(task.total_bytes)} (${progress.toFixed(1)}%)`
                    : loaded
                      ? `${formatBytes(task.downloaded_bytes)} 已下载`
                      : "正在连接服务器"}
                </span>
                {task.speed && <span>{task.speed}</span>}
                {task.eta && <span>剩余 {task.eta}</span>}
              </div>
            </div>
          )}

          {task.status === "Completed" && task.filepath && (
            <p className="mt-1 flex min-w-0 items-center gap-1 text-xs text-muted-foreground">
              <FolderOpen size={12} className="shrink-0" />
              <span className="truncate" title={task.filepath}>{task.filepath}</span>
            </p>
          )}
          {task.status === "Failed" && task.error && (
            <p className="mt-1 flex min-w-0 items-center gap-1 text-xs text-destructive">
              <AlertTriangle size={12} className="shrink-0" />
              <span className="truncate" title={task.error}>{task.error}</span>
            </p>
          )}
          {actionError && <p className="mt-1 truncate text-xs text-destructive" title={actionError}>{actionError}</p>}
        </div>

        <div className="ml-auto flex shrink-0 items-center gap-0.5">
          {task.status === "Completed" && (
            <>
              <DownloadDetailsButton
                controls={detailsId}
                expanded={detailsExpanded}
                onClick={() => setDetailsExpanded((expanded) => !expanded)}
              />
              <ActionButton label="打开文件" loading={pendingAction === "open"} disabled={pendingAction !== null} onClick={() => void runAction("open", () => openDownload(task.id))}>
                <FileDown size={15} />
              </ActionButton>
              <ActionButton label="在文件夹中显示" loading={pendingAction === "reveal"} disabled={pendingAction !== null} onClick={() => void runAction("reveal", () => revealDownload(task.id))}>
                <FolderOpen size={15} />
              </ActionButton>
            </>
          )}
          {isActive && (
            <>
              <ActionButton label="暂停下载" loading={pendingAction === "pause"} disabled={pendingAction !== null} onClick={() => void runAction("pause", () => isTorrent ? pauseTorrentDownload(task.id) : pauseFileDownload(task.id))}>
                <Pause size={15} />
              </ActionButton>
              <ActionButton label={isTorrent ? "取消 BT 任务" : "取消并删除未完成数据"} loading={pendingAction === "cancel"} disabled={pendingAction !== null} destructive onClick={confirmCancel}>
                <X size={15} />
              </ActionButton>
            </>
          )}
          {task.status === "Paused" && (
            <>
              <ActionButton label="继续下载" loading={pendingAction === "resume"} disabled={pendingAction !== null} onClick={() => void runAction("resume", () => isTorrent ? resumeTorrentDownload(task.id) : resumeFileDownload(task.id))}>
                <Play size={15} />
              </ActionButton>
              <ActionButton label={isTorrent ? "取消 BT 任务" : "取消并删除未完成数据"} loading={pendingAction === "cancel"} disabled={pendingAction !== null} destructive onClick={confirmCancel}>
                <X size={15} />
              </ActionButton>
            </>
          )}
          {task.status === "Failed" && (
            <TaskDiagnosticsButton
              controls={diagId}
              expanded={diagExpanded}
              onClick={() => setDiagExpanded((value) => !value)}
            />
          )}
          {(task.status === "Failed" || task.status === "Cancelled") && (
            <ActionButton label="重新下载" loading={pendingAction === "retry"} disabled={pendingAction !== null} onClick={() => void runAction("retry", () => retryDownload(task.id))}>
              <RotateCcw size={15} />
            </ActionButton>
          )}
          {isTerminal && (
            <ActionButton
              label="从列表移除"
              loading={pendingAction === "remove"}
              disabled={pendingAction !== null}
              destructive
              onClick={() => {
                const canDeleteLocalFile =
                  (task.status === "Completed" && !task.file_missing) ||
                  Boolean(task.filepath && !task.file_missing);
                confirmAction({
                  title: "移除下载记录？",
                  description: canDeleteLocalFile
                    ? `“${task.title}”将从列表移除，默认保留已下载的本地文件。`
                    : `“${task.title}”将从列表移除。`,
                  confirmLabel: "移除记录",
                  checkbox: canDeleteLocalFile
                    ? {
                        label: "同时删除本地原文件",
                        hint: isTorrent
                          ? "勾选后将从磁盘永久删除该 BT 任务对应的本地文件或文件夹，无法恢复。"
                          : "勾选后将从磁盘永久删除该文件，无法恢复。",
                        checkedDescription: `“${task.title}”将从列表移除，并永久删除对应的本地原文件。`,
                        checkedConfirmLabel: "移除并删除文件",
                      }
                    : undefined,
                  onConfirm: (deleteFiles) =>
                    void runAction("remove", () => removeTask(task.id, deleteFiles)),
                });
              }}
            >
              <Trash2 size={15} />
            </ActionButton>
          )}
        </div>
      </div>
      {task.status === "Completed" && (
        <DownloadDetails task={task} id={detailsId} expanded={detailsExpanded} />
      )}
      {task.status === "Failed" && (
        <TaskDiagnosticsPanel taskId={task.id} id={diagId} expanded={diagExpanded} />
      )}
      {contextMenu}
      {confirmationDialog}
    </article>
  );
}

export function FileDownload() {
  const { t } = useT();
  const urlInputRef = useRef<HTMLInputElement>(null);
  const filenameInputRef = useRef<HTMLInputElement>(null);
  const [url, setUrl] = useState("");
  const [filename, setFilename] = useState("");
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [isOpeningQbittorrent, setIsOpeningQbittorrent] = useState(false);
  const [pendingBulk, setPendingBulk] = useState<"pause" | "resume" | "retry" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const {
    tasks,
    startFileDownload,
    startTorrentDownload,
    startTorrentFileDownload,
    showQbittorrent,
    openBatchImport,
    pauseAllFileDownloads,
    resumeAllFileDownloads,
    retryAllFailedTasks,
    openDownload,
    revealDownload,
  } = useDownloadStore();
  const fileTasks = tasks.filter((task) => task.task_type === "File" || task.task_type === "Torrent");
  const activeCount = fileTasks.filter(
    (task) => task.status === "Downloading" || task.status === "Pending"
  ).length;
  const pausedCount = fileTasks.filter((task) => task.status === "Paused").length;
  const failedCount = fileTasks.filter(
    (task) => task.status === "Failed" || task.status === "Cancelled"
  ).length;
  const isMagnet = url.trim().toLowerCase().startsWith("magnet:");
  const valid = isDownloadSourceUrl(url.trim());
  const duplicateTask = useMemo(
    () => (valid ? findDuplicateCompletedTask(tasks, url.trim()) : null),
    [tasks, url, valid]
  );

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!valid || isSubmitting) return;
    setIsSubmitting(true);
    setError(null);
    try {
      if (isMagnet) {
        await startTorrentDownload(url.trim());
      } else {
        await startFileDownload(url.trim(), filename);
      }
      setUrl("");
      setFilename("");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setIsSubmitting(false);
    }
  };

  const paste = async () => {
    setError(null);
    try {
      setUrl(await readClipboardUrl());
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    }
  };

  const handleInputPaste = (event: React.ClipboardEvent<HTMLInputElement>) => {
    const pasted = event.clipboardData.getData("text");
    if (!pasted) return;
    const urls = extractAllUrls(pasted);
    if (urls.length > 1) {
      event.preventDefault();
      setError(null);
      openBatchImport(urls, "file");
    }
  };

  const handlePickTorrentFile = async () => {
    setError(null);
    try {
      const selected = await open({
        multiple: true,
        directory: false,
        filters: [{ name: "BitTorrent 种子文件", extensions: ["torrent"] }],
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      for (const path of paths) {
        await startTorrentFileDownload(path);
      }
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    }
  };

  const runBulkAction = async (
    action: "pause" | "resume" | "retry",
    fn: () => Promise<number>
  ) => {
    if (pendingBulk) return;
    setPendingBulk(action);
    setError(null);
    try {
      await fn();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setPendingBulk(null);
    }
  };

  const openQbittorrent = async () => {
    if (isOpeningQbittorrent) return;
    setIsOpeningQbittorrent(true);
    setError(null);
    try {
      await showQbittorrent();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setIsOpeningQbittorrent(false);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
      <div className="shrink-0 border-b border-border/60 bg-background px-6 py-4">
        <form onSubmit={submit} className="mx-auto max-w-4xl rounded-2xl border bg-card p-4">
          <div className="flex items-center gap-2 text-sm font-medium">
            <FileDown size={17} className="text-primary" />
            {t("files.newTitle")}
          </div>
          <div className="mt-3 grid gap-2 sm:grid-cols-[minmax(0,1fr)_11rem_auto]">
            <div className="relative min-w-0">
              <Link size={16} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground" />
              <input
                ref={urlInputRef}
                type="text"
                inputMode="url"
                value={url}
                onPaste={handleInputPaste}
                onChange={(event) => { setUrl(event.target.value); setError(null); }}
                placeholder={t("files.placeholder")}
                className={cn(
                  "h-10 w-full rounded-xl border border-input bg-background/60 py-2 pl-9 pr-8 text-sm outline-none transition-colors",
                  "focus:border-primary/65 focus:bg-card focus:ring-2 focus:ring-primary/15",
                  url && !valid && "border-destructive"
                )}
              />
              {url && (
                <button
                  type="button"
                  onClick={() => {
                    setUrl("");
                    setError(null);
                    urlInputRef.current?.focus();
                  }}
                  aria-label="清除链接"
                  title="清除链接"
                  className="absolute right-2 top-1/2 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
                >
                  <X size={14} />
                </button>
              )}
            </div>
            <div className="relative min-w-0">
              <input
                ref={filenameInputRef}
                type="text"
                value={filename}
                onChange={(event) => setFilename(event.target.value)}
                placeholder={isMagnet ? "BT 文件名由种子决定" : "自定义文件名（可选）"}
                disabled={isMagnet}
                className="h-10 w-full min-w-0 rounded-xl border border-input bg-background/60 pl-3 pr-8 text-sm outline-none transition-colors focus:border-primary/65 focus:bg-card focus:ring-2 focus:ring-primary/15 disabled:cursor-not-allowed disabled:bg-muted disabled:text-muted-foreground"
              />
              {filename && !isMagnet && (
                <button
                  type="button"
                  onClick={() => {
                    setFilename("");
                    filenameInputRef.current?.focus();
                  }}
                  aria-label="清除文件名"
                  title="清除文件名"
                  className="absolute right-2 top-1/2 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
                >
                  <X size={14} />
                </button>
              )}
            </div>
            <div className="flex gap-2">
              <button
                type="button"
                title="选择本地 .torrent 种子文件"
                aria-label="选择本地种子文件"
                onClick={() => void handlePickTorrentFile()}
                className="flex h-10 w-10 items-center justify-center rounded-xl border bg-background/60 text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
              >
                <FileUp size={17} />
              </button>
              <button
                type="button"
                title="批量导入直链或磁力链接"
                aria-label="批量导入链接"
                onClick={() => openBatchImport(valid ? [url.trim()] : [], "file")}
                className="flex h-10 w-10 items-center justify-center rounded-xl border bg-background/60 text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
              >
                <ListPlus size={17} />
              </button>
              <button type="button" title="从剪贴板粘贴链接" aria-label="从剪贴板粘贴链接" onClick={() => void paste()} className="flex h-10 w-10 items-center justify-center rounded-xl border bg-background/60 text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground">
                <ClipboardPaste size={17} />
              </button>
              <button type="submit" disabled={!valid || isSubmitting} className="flex h-10 items-center gap-1.5 rounded-xl bg-primary px-3.5 text-sm font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:cursor-not-allowed disabled:opacity-45">
                {isSubmitting ? <Loader2 size={16} className="animate-spin" /> : <FileDown size={16} />}
                {t("files.download")}
              </button>
            </div>
          </div>
          {duplicateTask && (
            <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 rounded-xl border border-warning/35 bg-warning/10 px-3 py-2 text-xs">
              <span className="flex min-w-0 items-center gap-1.5 text-foreground">
                <CheckCircle2 size={13} className="shrink-0 text-warning" />
                <span className="truncate">
                  已下载过此链接：<strong className="font-medium">{duplicateTask.title}</strong>
                </span>
              </span>
              <div className="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => void openDownload(duplicateTask.id)}
                  className="inline-flex h-6 items-center gap-1 rounded border bg-card px-2 text-[11px] font-medium hover:bg-secondary"
                >
                  打开文件
                </button>
                <button
                  type="button"
                  onClick={() => void revealDownload(duplicateTask.id)}
                  className="inline-flex h-6 items-center gap-1 rounded border bg-card px-2 text-[11px] font-medium hover:bg-secondary"
                >
                  定位文件夹
                </button>
              </div>
            </div>
          )}
          {error && <p className="mt-2 text-xs text-destructive">{error}</p>}
        </form>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">
        <section className="mx-auto max-w-4xl overflow-hidden rounded-2xl border bg-card px-4">
          <div className="flex min-h-12 flex-wrap items-center justify-between gap-2 border-b py-2.5">
            <h2 className="text-sm font-medium">{t("files.listTitle")}</h2>
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-xs text-muted-foreground">
                {t("tasks.activeCount", { count: activeCount })}
              </span>
              {activeCount > 0 && (
                <button
                  type="button"
                  disabled={pendingBulk !== null}
                  onClick={() => void runBulkAction("pause", pauseAllFileDownloads)}
                  className="flex h-7 items-center gap-1 rounded-md border bg-background/60 px-2 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-45"
                >
                  {pendingBulk === "pause" ? <Loader2 size={12} className="animate-spin" /> : <Pause size={12} />}
                  {t("files.pauseAll")}
                </button>
              )}
              {pausedCount > 0 && (
                <button
                  type="button"
                  disabled={pendingBulk !== null}
                  onClick={() => void runBulkAction("resume", resumeAllFileDownloads)}
                  className="flex h-7 items-center gap-1 rounded-md border bg-background/60 px-2 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-45"
                >
                  {pendingBulk === "resume" ? <Loader2 size={12} className="animate-spin" /> : <Play size={12} />}
                  {t("files.resumeAll")}
                </button>
              )}
              {failedCount > 0 && (
                <button
                  type="button"
                  disabled={pendingBulk !== null}
                  onClick={() => void runBulkAction("retry", () => retryAllFailedTasks("file"))}
                  className="flex h-7 items-center gap-1 rounded-md border bg-background/60 px-2 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-45"
                >
                  {pendingBulk === "retry" ? <Loader2 size={12} className="animate-spin" /> : <RotateCcw size={12} />}
                  {t("tasks.retryFailed", { count: failedCount })}
                </button>
              )}
              <button
                type="button"
                title="打开 qBittorrent"
                onClick={() => void openQbittorrent()}
                disabled={isOpeningQbittorrent}
                className="flex h-8 items-center gap-1.5 rounded-lg border bg-background/60 px-2.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:cursor-not-allowed disabled:opacity-45"
              >
                {isOpeningQbittorrent ? <Loader2 size={14} className="animate-spin" /> : <ExternalLink size={14} />}
                qBittorrent
              </button>
              <ClearInvalidRecordsButton disabled={pendingBulk !== null} />
            </div>
          </div>
          {fileTasks.length === 0 ? (
            <div className="flex min-h-48 flex-col items-center justify-center py-8 text-center">
              <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-2xl bg-secondary text-muted-foreground">
                <FileDown size={22} strokeWidth={1.6} />
              </div>
              <p className="font-editorial text-sm font-medium text-foreground">{t("files.emptyTitle")}</p>
            </div>
          ) : (
            <div>{fileTasks.map((task) => <FileTaskItem key={task.id} task={task} />)}</div>
          )}
        </section>
      </div>
    </div>
  );
}
