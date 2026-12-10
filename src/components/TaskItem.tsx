import { useId, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Clock,
  Eye,
  FilePlay,
  FolderOpen,
  Loader2,
  RotateCcw,
  Smartphone,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import { DownloadTask, useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform } from "@/lib/platform";
import { getTaskOptionBadges } from "@/lib/mediaOptions";
import { cn } from "@/lib/utils";
import { useTaskLinkContextMenu } from "./TaskLinkContextMenu";
import { DownloadDetails, DownloadDetailsButton } from "./DownloadDetails";
import { TaskDiagnosticsButton, TaskDiagnosticsPanel } from "./TaskDiagnostics";
import { MediaLightbox } from "./MediaLightbox";
import { LanShareModal } from "./LanShareModal";
import { useConfirmation } from "./ConfirmationDialog";

type ActionName = "open" | "reveal" | "retry" | "remove" | "cancel";

function StatusIcon({ status }: { status: DownloadTask["status"] }) {
  const iconMap: Record<string, ReactNode> = {
    Completed: <CheckCircle2 size={16} className="text-success" />,
    Failed: <XCircle size={16} className="text-destructive" />,
    Cancelled: <X size={16} className="text-muted-foreground" />,
    Downloading: <Loader2 size={16} className="animate-spin text-primary" />,
    Pending: <Clock size={16} className="text-muted-foreground" />,
    Paused: <Clock size={16} className="text-warning" />,
  };

  return (
    <span className="flex h-4 w-4 shrink-0 items-center justify-center">
      {iconMap[status] || <Clock size={16} className="text-muted-foreground" />}
    </span>
  );
}

function StatusBadge({ status }: { status: DownloadTask["status"] }) {
  const styles: Record<string, string> = {
    Completed: "bg-success/10 text-success",
    Failed: "bg-destructive/10 text-destructive",
    Cancelled: "bg-muted text-muted-foreground",
    Downloading: "bg-primary/10 text-primary",
    Paused: "bg-warning/10 text-warning",
    Pending: "bg-muted text-muted-foreground",
  };
  const labels: Record<string, string> = {
    Completed: "已完成",
    Failed: "失败",
    Cancelled: "已取消",
    Downloading: "下载中",
    Paused: "已暂停",
    Pending: "等待中",
  };

  return (
    <span
      className={cn(
        "rounded-full px-2 py-0.5 text-xs font-medium",
        styles[status] || styles.Pending
      )}
    >
      {labels[status] || status}
    </span>
  );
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
      onClick={onClick}
      disabled={disabled || loading}
      aria-label={label}
      title={label}
      className={cn(
        "flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-muted-foreground transition-colors",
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

export function TaskItem({ task }: { task: DownloadTask }) {
  const {
    cancelDownload,
    retryDownload,
    openDownload,
    revealDownload,
    removeTask,
  } = useDownloadStore();
  const [pendingAction, setPendingAction] = useState<ActionName | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [detailsExpanded, setDetailsExpanded] = useState(false);
  const [diagExpanded, setDiagExpanded] = useState(false);
  const [lightboxOpen, setLightboxOpen] = useState(false);
  const [lanShareOpen, setLanShareOpen] = useState(false);
  const detailsId = useId();
  const diagId = useId();
  const { confirmAction, confirmationDialog } = useConfirmation();
  const { onContextMenu, contextMenu } = useTaskLinkContextMenu(task.url);
  const platform = detectPlatform(task.url);
  const optionBadges = getTaskOptionBadges(task.options);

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

  const isActive =
    task.status === "Downloading" ||
    task.status === "Pending" ||
    task.status === "Paused";
  const canRetry =
    task.status === "Completed" ||
    task.status === "Failed" ||
    task.status === "Cancelled";
  const fragments = task.task_type === "Video" && task.status === "Downloading"
    ? task.fragments
    : undefined;
  const fragmentLabel = fragments && (
    fragments.total === null
      ? `已下载 ${fragments.completed} 个分片`
      : `分片 ${fragments.completed} / ${fragments.total}`
  );
  const percent = Math.min(task.progress, task.task_type === "Video" ? 99.9 : 100);
  const hasMeasuredProgress = percent > 0 || fragments?.total != null;
  const isProcessing =
    task.status === "Downloading" && !fragments && task.progress >= 100;
  const progressLabel =
    task.status === "Pending"
      ? "等待下载…"
      : isProcessing
        ? "正在处理文件…"
        : hasMeasuredProgress
          ? `${percent.toFixed(1)}%`
          : fragments ? null : "正在准备媒体…";

  return (
    <div
      onContextMenu={onContextMenu}
      className="group rounded-2xl border bg-card p-3.5 transition-colors hover:border-foreground/15"
    >
      <div className="flex flex-wrap items-center gap-3 sm:flex-nowrap">
        {task.thumbnail ? (
          <img
            src={task.thumbnail}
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
            <StatusIcon status={task.status} />
            <p className="truncate text-sm font-medium">{task.title || task.url}</p>
            {task.task_type === "Image" && (
              <span className="shrink-0 rounded bg-primary/10 px-1.5 py-0.5 text-[10px] text-primary">
                图片
              </span>
            )}
            {optionBadges.map((badge) => (
              <span
                key={badge}
                className="shrink-0 rounded bg-secondary px-1.5 py-0.5 text-[10px] font-medium text-secondary-foreground"
              >
                {badge}
              </span>
            ))}
          </div>

          {(task.status === "Downloading" || task.status === "Pending") && (
            <div className="mt-2">
              <div
                role="progressbar"
                aria-label="下载进度"
                aria-valuenow={hasMeasuredProgress ? percent : undefined}
                aria-valuetext={isProcessing ? progressLabel ?? undefined : undefined}
                className="relative h-1.5 w-full overflow-hidden rounded-full bg-secondary"
              >
                {hasMeasuredProgress ? (
                  <div
                    className="h-full rounded-full bg-primary transition-[width] duration-300 motion-reduce:transition-none"
                    style={{ width: `${percent}%` }}
                  />
                ) : (
                  <div className="download-progress-indeterminate absolute inset-y-0 w-1/3 rounded-full bg-primary motion-reduce:animate-none" />
                )}
              </div>
              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-muted-foreground tabular-nums">
                {fragmentLabel && <span className="font-medium text-primary">{fragmentLabel}</span>}
                {fragments && (
                  <span>{fragments.parallelism > 1 ? `并行上限 ${fragments.parallelism} 路` : "单路下载"}</span>
                )}
                {progressLabel && <span>{progressLabel}</span>}
                {task.speed && <span>{task.speed}</span>}
                {task.eta && <span>剩余 {task.eta}</span>}
              </div>
            </div>
          )}

          {task.status === "Failed" && task.error && (
            <p className="mt-1 flex items-center gap-1 text-xs text-destructive">
              <AlertTriangle size={12} className="shrink-0" />
              <span className="truncate" title={task.error}>
                {task.error}
              </span>
            </p>
          )}

          {task.status === "Completed" && task.filepath && (
            <div className="mt-1 flex min-w-0 items-center gap-1 text-xs text-muted-foreground">
              <FolderOpen size={12} className="shrink-0" />
              <span className="truncate" title={task.filepath}>
                {task.filepath}
              </span>
            </div>
          )}

          {actionError && (
            <p className="mt-1 truncate text-xs text-destructive" title={actionError}>
              {actionError}
            </p>
          )}
        </div>

        <div className="flex w-full shrink-0 items-center justify-between gap-2 sm:w-auto">
          <StatusBadge status={task.status} />
          <div className="flex items-center justify-end gap-1">
            {task.status === "Completed" && (
              <>
                {task.filepath && !task.file_missing && (
                  <>
                    <ActionButton
                      label="内置预览 / FFmpeg 工具箱"
                      disabled={pendingAction !== null}
                      onClick={() => setLightboxOpen(true)}
                    >
                      <Eye size={14} />
                    </ActionButton>
                    <ActionButton
                      label="扫码传到手机相册"
                      disabled={pendingAction !== null}
                      onClick={() => setLanShareOpen(true)}
                    >
                      <Smartphone size={14} />
                    </ActionButton>
                  </>
                )}
                <DownloadDetailsButton
                  controls={detailsId}
                  expanded={detailsExpanded}
                  onClick={() => setDetailsExpanded((expanded) => !expanded)}
                />
                <ActionButton
                  label="打开文件"
                  loading={pendingAction === "open"}
                  disabled={pendingAction !== null}
                  onClick={() =>
                    void runAction("open", () => openDownload(task.id))
                  }
                >
                  <FilePlay size={14} />
                </ActionButton>
                <ActionButton
                  label="在文件夹中显示"
                  loading={pendingAction === "reveal"}
                  disabled={pendingAction !== null}
                  onClick={() =>
                    void runAction("reveal", () => revealDownload(task.id))
                  }
                >
                  <FolderOpen size={14} />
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

            {canRetry && (
              <ActionButton
                label={task.status === "Completed" ? "重新下载" : "重试"}
                loading={pendingAction === "retry"}
                disabled={pendingAction !== null}
                onClick={() =>
                  void runAction("retry", () => retryDownload(task.id))
                }
              >
                <RotateCcw size={14} />
              </ActionButton>
            )}

            {isActive && (
              <ActionButton
                label="取消下载"
                loading={pendingAction === "cancel"}
                disabled={pendingAction !== null}
                destructive
                onClick={() => confirmAction({
                  title: "取消下载？",
                  description: `将停止下载“${task.title || task.url}”。`,
                  confirmLabel: "取消下载",
                  onConfirm: () => void runAction("cancel", () => cancelDownload(task.id)),
                })}
              >
                <X size={14} />
              </ActionButton>
            )}

            {!isActive && (
              <ActionButton
                label="从列表移除"
                loading={pendingAction === "remove"}
                disabled={pendingAction !== null}
                destructive
                onClick={() => {
                  const canDeleteLocalFile =
                    (task.status === "Completed" && !task.file_missing) ||
                    Boolean(task.filepath && !task.file_missing);
                  const displayName = task.title || task.url;
                  confirmAction({
                    title: "移除下载记录？",
                    description: canDeleteLocalFile
                      ? `“${displayName}”将从列表移除，默认保留已下载的本地文件。`
                      : `“${displayName}”将从列表移除。`,
                    confirmLabel: "移除记录",
                    checkbox: canDeleteLocalFile
                      ? {
                          label: "同时删除本地原文件",
                          hint: "勾选后将从磁盘永久删除该文件，无法恢复。",
                          checkedDescription: `“${displayName}”将从列表移除，并永久删除对应的本地原文件。`,
                          checkedConfirmLabel: "移除并删除文件",
                        }
                      : undefined,
                    onConfirm: (deleteFiles) =>
                      void runAction("remove", () => removeTask(task.id, deleteFiles)),
                  });
                }}
              >
                <Trash2 size={14} />
              </ActionButton>
            )}
          </div>
        </div>
      </div>
      {task.status === "Completed" && (
        <DownloadDetails task={task} id={detailsId} expanded={detailsExpanded} />
      )}
      {task.status === "Failed" && (
        <TaskDiagnosticsPanel taskId={task.id} id={diagId} expanded={diagExpanded} />
      )}
      {lightboxOpen && (
        <MediaLightbox task={task} onClose={() => setLightboxOpen(false)} />
      )}
      {lanShareOpen && task.filepath && (
        <LanShareModal
          filepath={task.filepath}
          title={task.title}
          onClose={() => setLanShareOpen(false)}
        />
      )}
      {contextMenu}
      {confirmationDialog}
    </div>
  );
}
