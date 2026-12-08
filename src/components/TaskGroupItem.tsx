import { useEffect, useId, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  Clock,
  FilePlay,
  Film,
  FolderOpen,
  Image as ImageIcon,
  Layers,
  Loader2,
  RotateCcw,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import { type DownloadTask, useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform } from "@/lib/platform";
import {
  extractBasename,
  type TaskGroup,
  type TaskGroupStatus,
} from "@/lib/taskGroups";
import { cn } from "@/lib/utils";
import { useTaskLinkContextMenu } from "./TaskLinkContextMenu";
import { DownloadDetails, DownloadDetailsButton } from "./DownloadDetails";
import { useConfirmation } from "./ConfirmationDialog";

type GroupActionName = "open-folder" | "retry-failed" | "cancel-all" | "remove-all";
type ChildActionName = "open" | "reveal" | "retry" | "remove" | "cancel";

function GroupStatusIcon({ status }: { status: TaskGroupStatus }) {
  const iconMap: Record<TaskGroupStatus, ReactNode> = {
    Completed: <CheckCircle2 size={16} className="text-success" />,
    PartialFailed: <AlertTriangle size={16} className="text-warning" />,
    Failed: <XCircle size={16} className="text-destructive" />,
    Cancelled: <X size={16} className="text-muted-foreground" />,
    Downloading: <Loader2 size={16} className="animate-spin text-primary" />,
    Pending: <Clock size={16} className="text-muted-foreground" />,
  };

  return (
    <span className="flex h-4 w-4 shrink-0 items-center justify-center">
      {iconMap[status]}
    </span>
  );
}

function GroupStatusBadge({ group }: { group: TaskGroup }) {
  const styles: Record<TaskGroupStatus, string> = {
    Completed: "bg-success/10 text-success",
    PartialFailed: "bg-warning/15 text-warning",
    Failed: "bg-destructive/10 text-destructive",
    Cancelled: "bg-muted text-muted-foreground",
    Downloading: "bg-primary/10 text-primary",
    Pending: "bg-muted text-muted-foreground",
  };
  const label = (() => {
    switch (group.status) {
      case "Completed":
        return `已完成 ${group.completedCount}/${group.totalCount}`;
      case "Downloading":
        return `下载中 ${group.completedCount}/${group.totalCount}`;
      case "Pending":
        return `等待中 0/${group.totalCount}`;
      case "PartialFailed":
        return `部分完成 ${group.completedCount}/${group.totalCount}`;
      case "Failed":
        return "全部失败";
      case "Cancelled":
        return "已取消";
    }
  })();

  return (
    <span
      className={cn(
        "shrink-0 rounded-full px-2 py-0.5 text-xs font-medium tabular-nums",
        styles[group.status]
      )}
    >
      {label}
    </span>
  );
}

function ChildStatusIcon({ status }: { status: DownloadTask["status"] }) {
  const iconMap: Record<string, ReactNode> = {
    Completed: <CheckCircle2 size={14} className="text-success" />,
    Failed: <XCircle size={14} className="text-destructive" />,
    Cancelled: <X size={14} className="text-muted-foreground" />,
    Downloading: <Loader2 size={14} className="animate-spin text-primary" />,
    Pending: <Clock size={14} className="text-muted-foreground" />,
    Paused: <Clock size={14} className="text-warning" />,
  };

  return (
    <span className="flex h-3.5 w-3.5 shrink-0 items-center justify-center">
      {iconMap[status] || <Clock size={14} className="text-muted-foreground" />}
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
  onClick: (event: React.MouseEvent<HTMLButtonElement>) => void;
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

function TaskGroupChildRow({
  task,
  indexLabel,
  isMixedGroup,
}: {
  task: DownloadTask;
  indexLabel: string;
  isMixedGroup: boolean;
}) {
  const {
    cancelDownload,
    retryDownload,
    openDownload,
    revealDownload,
    removeTask,
  } = useDownloadStore();
  const [pendingAction, setPendingAction] = useState<ChildActionName | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [detailsExpanded, setDetailsExpanded] = useState(false);
  const detailsId = useId();
  const { confirmAction, confirmationDialog } = useConfirmation();
  const { onContextMenu, contextMenu } = useTaskLinkContextMenu(task.url);

  const runAction = async (name: ChildActionName, action: () => Promise<void>) => {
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
  const fragments =
    task.task_type === "Video" && task.status === "Downloading"
      ? task.fragments
      : undefined;
  const fragmentLabel =
    fragments &&
    (fragments.total === null
      ? `已下载 ${fragments.completed} 个分片`
      : `分片 ${fragments.completed}/${fragments.total}`);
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
          : fragments
            ? null
            : "准备中…";

  return (
    <div
      onContextMenu={onContextMenu}
      className="rounded-lg border border-border/70 bg-background/70 px-2.5 py-2 transition-colors hover:bg-accent/35"
    >
      <div className="flex flex-wrap items-center gap-2.5 sm:flex-nowrap">
        <span className="w-6 shrink-0 text-center text-[11px] font-medium text-muted-foreground tabular-nums">
          {indexLabel}
        </span>

        {task.thumbnail ? (
          <img
            src={task.thumbnail}
            alt=""
            referrerPolicy="no-referrer"
            className="h-9 w-14 shrink-0 rounded object-cover"
          />
        ) : (
          <div className="flex h-9 w-14 shrink-0 items-center justify-center rounded bg-secondary text-muted-foreground">
            {task.task_type === "Image" ? <ImageIcon size={15} /> : <Film size={15} />}
          </div>
        )}

        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
            <ChildStatusIcon status={task.status} />
            <p className="truncate text-xs font-medium" title={task.title || task.url}>
              {task.title || task.url}
            </p>
            {isMixedGroup && (
              <span className="shrink-0 rounded bg-primary/10 px-1.5 py-0.5 text-[10px] text-primary">
                {task.task_type === "Image" ? "图片" : "视频"}
              </span>
            )}
          </div>

          {(task.status === "Downloading" || task.status === "Pending") && (
            <div className="mt-1">
              <div
                role="progressbar"
                aria-label="子项下载进度"
                aria-valuenow={hasMeasuredProgress ? percent : undefined}
                className="relative h-1 w-full overflow-hidden rounded-full bg-secondary"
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
              <div className="mt-0.5 flex flex-wrap items-center gap-x-2.5 text-[11px] text-muted-foreground tabular-nums">
                {fragmentLabel && (
                  <span className="font-medium text-primary">{fragmentLabel}</span>
                )}
                {progressLabel && <span>{progressLabel}</span>}
                {task.speed && <span>{task.speed}</span>}
                {task.eta && <span>剩余 {task.eta}</span>}
              </div>
            </div>
          )}

          {task.status === "Failed" && task.error && (
            <p className="mt-0.5 flex items-center gap-1 text-[11px] text-destructive">
              <AlertTriangle size={11} className="shrink-0" />
              <span className="truncate" title={task.error}>
                {task.error}
              </span>
            </p>
          )}

          {task.status === "Cancelled" && (
            <p className="mt-0.5 text-[11px] text-muted-foreground">已取消</p>
          )}

          {task.status === "Completed" && (
            <div className="mt-0.5 flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground">
              {task.file_missing ? (
                <span className="text-destructive">本地文件已移动或删除</span>
              ) : task.filepath ? (
                <span className="truncate" title={task.filepath}>
                  {extractBasename(task.filepath)}
                </span>
              ) : (
                <span>已完成</span>
              )}
            </div>
          )}

          {actionError && (
            <p className="mt-0.5 truncate text-[11px] text-destructive" title={actionError}>
              {actionError}
            </p>
          )}
        </div>

        <div className="flex shrink-0 items-center justify-end gap-0.5">
          {task.status === "Completed" && (
            <>
              <DownloadDetailsButton
                controls={detailsId}
                expanded={detailsExpanded}
                onClick={() => setDetailsExpanded((expanded) => !expanded)}
              />
              <ActionButton
                label="打开文件"
                loading={pendingAction === "open"}
                disabled={pendingAction !== null}
                onClick={(event) => {
                  event.stopPropagation();
                  void runAction("open", () => openDownload(task.id));
                }}
              >
                <FilePlay size={13} />
              </ActionButton>
              <ActionButton
                label="在文件夹中定位"
                loading={pendingAction === "reveal"}
                disabled={pendingAction !== null}
                onClick={(event) => {
                  event.stopPropagation();
                  void runAction("reveal", () => revealDownload(task.id));
                }}
              >
                <FolderOpen size={13} />
              </ActionButton>
            </>
          )}

          {canRetry && (
            <ActionButton
              label={task.status === "Completed" ? "重新下载该项" : "重试该项"}
              loading={pendingAction === "retry"}
              disabled={pendingAction !== null}
              onClick={(event) => {
                event.stopPropagation();
                void runAction("retry", () => retryDownload(task.id));
              }}
            >
              <RotateCcw size={13} />
            </ActionButton>
          )}

          {isActive && (
            <ActionButton
              label="取消该项下载"
              loading={pendingAction === "cancel"}
              disabled={pendingAction !== null}
              destructive
              onClick={(event) => {
                event.stopPropagation();
                void runAction("cancel", () => cancelDownload(task.id));
              }}
            >
              <X size={13} />
            </ActionButton>
          )}

          {!isActive && (
            <ActionButton
              label="移除该条记录"
              loading={pendingAction === "remove"}
              disabled={pendingAction !== null}
              destructive
              onClick={(event) => {
                event.stopPropagation();
                const canDeleteLocalFile =
                  (task.status === "Completed" && !task.file_missing) ||
                  Boolean(task.filepath && !task.file_missing);
                const displayName = task.title || task.url;
                confirmAction({
                  title: "移除该条下载记录？",
                  description: canDeleteLocalFile
                    ? `“${displayName}”将从该分组移除，默认保留已下载的本地文件。`
                    : `“${displayName}”将从该分组移除。`,
                  confirmLabel: "移除记录",
                  checkbox: canDeleteLocalFile
                    ? {
                        label: "同时删除本地原文件",
                        hint: "勾选后将从磁盘永久删除该文件，无法恢复。",
                        checkedDescription: `“${displayName}”将从该分组移除，并永久删除对应的本地原文件。`,
                        checkedConfirmLabel: "移除并删除文件",
                      }
                    : undefined,
                  onConfirm: (deleteFiles) =>
                    void runAction("remove", () => removeTask(task.id, deleteFiles)),
                });
              }}
            >
              <Trash2 size={13} />
            </ActionButton>
          )}
        </div>
      </div>

      {task.status === "Completed" && (
        <DownloadDetails task={task} id={detailsId} expanded={detailsExpanded} />
      )}
      {contextMenu}
      {confirmationDialog}
    </div>
  );
}

export function TaskGroupItem({
  group,
  defaultExpanded = false,
  forceExpanded = false,
}: {
  group: TaskGroup;
  defaultExpanded?: boolean;
  forceExpanded?: boolean;
}) {
  const { openGroupFolder, cancelGroup, removeGroup, retryGroupFailed } =
    useDownloadStore();
  const [expanded, setExpanded] = useState(defaultExpanded || forceExpanded);
  const [pendingAction, setPendingAction] = useState<GroupActionName | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const listId = useId();
  const { confirmAction, confirmationDialog } = useConfirmation();
  const { onContextMenu, contextMenu } = useTaskLinkContextMenu(group.url);
  const platform = detectPlatform(group.url);

  useEffect(() => {
    if (forceExpanded) {
      setExpanded(true);
    }
  }, [forceExpanded]);

  const runGroupAction = async (
    name: GroupActionName,
    action: () => Promise<void>
  ) => {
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

  const isMixedGroup = group.hasVideo && group.hasImage;
  const groupKindLabel = isMixedGroup
    ? "图文集"
    : group.hasImage
      ? "图片集"
      : "视频集";
  const isActive = group.activeCount > 0;
  const retryableCount = group.failedCount + group.cancelledCount;
  const canOpenFolder = Boolean(group.dir) || group.completedCount > 0;
  const indexWidth = Math.max(2, String(group.totalCount).length);
  const activeSpeeds = group.tasks
    .filter((task) => task.status === "Downloading" && task.speed)
    .map((task) => task.speed);

  return (
    <div className="rounded-2xl border bg-card p-3.5 transition-colors hover:border-foreground/15">
      <div
        onContextMenu={onContextMenu}
        onClick={() => setExpanded((current) => !current)}
        className="flex cursor-pointer flex-wrap items-center gap-3 select-none sm:flex-nowrap"
      >
        <div className="relative h-12 w-20 shrink-0 overflow-hidden rounded-lg">
          {group.thumbnail ? (
            <img
              src={group.thumbnail}
              alt=""
              referrerPolicy="no-referrer"
              className="h-full w-full object-cover"
            />
          ) : (
            <div
              className="flex h-full w-full items-center justify-center text-lg"
              style={{ backgroundColor: platform.color + "20" }}
            >
              {platform.icon}
            </div>
          )}
          <span className="absolute bottom-1 right-1 flex items-center gap-0.5 rounded bg-black/75 px-1.5 py-0.5 text-[10px] font-medium text-white tabular-nums">
            <Layers size={10} />
            {group.totalCount}
          </span>
        </div>

        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <GroupStatusIcon status={group.status} />
            <p className="truncate text-sm font-medium" title={group.title}>
              {group.title}
            </p>
            <span className="shrink-0 rounded bg-primary/10 px-1.5 py-0.5 text-[10px] font-medium text-primary">
              {groupKindLabel} · {group.totalCount} 项
            </span>
          </div>

          {isActive && (
            <div className="mt-2">
              <div
                role="progressbar"
                aria-label="分组总进度"
                aria-valuenow={Math.round(group.overallProgress)}
                className="relative h-1.5 w-full overflow-hidden rounded-full bg-secondary"
              >
                {group.overallProgress > 0 ? (
                  <div
                    className="h-full rounded-full bg-primary transition-[width] duration-300 motion-reduce:transition-none"
                    style={{ width: `${group.overallProgress}%` }}
                  />
                ) : (
                  <div className="download-progress-indeterminate absolute inset-y-0 w-1/3 rounded-full bg-primary motion-reduce:animate-none" />
                )}
              </div>
              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-muted-foreground tabular-nums">
                <span>
                  已完成 {group.completedCount} / {group.totalCount}
                </span>
                {group.downloadingCount > 0 && (
                  <span className="text-primary">
                    {group.downloadingCount} 个下载中
                  </span>
                )}
                {group.failedCount > 0 && (
                  <span className="text-destructive">
                    {group.failedCount} 个失败
                  </span>
                )}
                <span>{group.overallProgress.toFixed(1)}%</span>
                {activeSpeeds.length === 1 && <span>{activeSpeeds[0]}</span>}
              </div>
            </div>
          )}

          {!isActive && group.status === "PartialFailed" && (
            <p className="mt-1 flex items-center gap-1.5 text-xs text-warning">
              <AlertTriangle size={12} className="shrink-0" />
              <span className="truncate">
                已完成 {group.completedCount} 项
                {group.failedCount > 0 ? ` · ${group.failedCount} 项失败` : ""}
                {group.cancelledCount > 0
                  ? ` · ${group.cancelledCount} 项已取消`
                  : ""}
              </span>
            </p>
          )}

          {!isActive && group.status === "Failed" && (
            <p className="mt-1 flex items-center gap-1 text-xs text-destructive">
              <AlertTriangle size={12} className="shrink-0" />
              <span className="truncate">
                全部 {group.failedCount} 项下载失败，展开查看详情或重试
              </span>
            </p>
          )}

          {!isActive && group.status === "Cancelled" && (
            <p className="mt-1 text-xs text-muted-foreground">
              {group.cancelledCount} 项已取消
            </p>
          )}

          {!isActive &&
            (group.status === "Completed" || group.status === "PartialFailed") &&
            group.dir && (
              <div className="mt-1 flex min-w-0 items-center gap-1 text-xs text-muted-foreground">
                <FolderOpen size={12} className="shrink-0" />
                <span className="truncate" title={group.dir}>
                  {group.dir}
                </span>
                {group.missingCount > 0 && (
                  <span className="shrink-0 text-destructive">
                    （{group.missingCount} 项缺失）
                  </span>
                )}
              </div>
            )}

          {actionError && (
            <p className="mt-1 truncate text-xs text-destructive" title={actionError}>
              {actionError}
            </p>
          )}
        </div>

        <div
          className="flex w-full shrink-0 items-center justify-between gap-2 sm:w-auto"
          onClick={(event) => event.stopPropagation()}
        >
          <GroupStatusBadge group={group} />
          <div className="flex items-center justify-end gap-1">
            <button
              type="button"
              aria-controls={listId}
              aria-expanded={expanded}
              onClick={() => setExpanded((current) => !current)}
              className="group/expand flex h-7 shrink-0 items-center gap-1 whitespace-nowrap rounded-md px-2 text-xs font-medium text-primary transition-colors hover:bg-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring aria-expanded:bg-accent"
            >
              {expanded ? "收起" : "展开"}
              <ChevronDown
                size={13}
                aria-hidden="true"
                className="transition-transform group-aria-expanded/expand:rotate-180"
              />
            </button>

            {canOpenFolder && (
              <ActionButton
                label="打开分组文件夹"
                loading={pendingAction === "open-folder"}
                disabled={pendingAction !== null}
                onClick={() =>
                  void runGroupAction("open-folder", () =>
                    openGroupFolder(group.id)
                  )
                }
              >
                <FolderOpen size={14} />
              </ActionButton>
            )}

            {retryableCount > 0 && (
              <ActionButton
                label={`重试未完成项 (${retryableCount})`}
                loading={pendingAction === "retry-failed"}
                disabled={pendingAction !== null}
                onClick={() =>
                  void runGroupAction("retry-failed", () =>
                    retryGroupFailed(group.id)
                  )
                }
              >
                <RotateCcw size={14} />
              </ActionButton>
            )}

            {isActive && (
              <ActionButton
                label="取消整组下载"
                loading={pendingAction === "cancel-all"}
                disabled={pendingAction !== null}
                destructive
                onClick={() =>
                  confirmAction({
                    title: "取消整组下载？",
                    description: `将停止“${group.title}”中剩余 ${group.activeCount} 个进行中的下载。已完成的文件会保留。`,
                    confirmLabel: "取消下载",
                    onConfirm: () =>
                      void runGroupAction("cancel-all", () =>
                        cancelGroup(group.id)
                      ),
                  })
                }
              >
                <X size={14} />
              </ActionButton>
            )}

            {!isActive && (
              <ActionButton
                label="移除整组记录"
                loading={pendingAction === "remove-all"}
                disabled={pendingAction !== null}
                destructive
                onClick={() => {
                  const deletableFileCount = group.tasks.filter(
                    (task) =>
                      (task.status === "Completed" && !task.file_missing) ||
                      Boolean(task.filepath && !task.file_missing)
                  ).length;
                  confirmAction({
                    title: "移除整组下载记录？",
                    description:
                      deletableFileCount > 0
                        ? `“${group.title}”中的 ${group.totalCount} 条记录将从列表移除，默认保留已下载的本地文件。`
                        : `“${group.title}”中的 ${group.totalCount} 条记录将从列表移除。`,
                    confirmLabel: "移除记录",
                    checkbox:
                      deletableFileCount > 0
                        ? {
                            label: `同时删除本地原文件（${deletableFileCount} 个）`,
                            hint: "勾选后将从磁盘永久删除该分组已下载的文件，无法恢复。",
                            checkedDescription: `“${group.title}”中的 ${group.totalCount} 条记录将从列表移除，并永久删除对应的本地原文件。`,
                            checkedConfirmLabel: "移除并删除文件",
                          }
                        : undefined,
                    onConfirm: (deleteFiles) =>
                      void runGroupAction("remove-all", () =>
                        removeGroup(group.id, deleteFiles)
                      ),
                  });
                }}
              >
                <Trash2 size={14} />
              </ActionButton>
            )}
          </div>
        </div>
      </div>

      <div id={listId} hidden={!expanded}>
        {expanded && (
          <div className="mt-3 border-t pt-2.5">
            <div className="max-h-96 space-y-1.5 overflow-y-auto pr-1">
              {group.tasks.map((task, idx) => {
                const displayIndex = task.group_index ?? task.playlist_index ?? idx + 1;
                const indexLabel = String(displayIndex).padStart(indexWidth, "0");
                return (
                  <TaskGroupChildRow
                    key={task.id}
                    task={task}
                    indexLabel={indexLabel}
                    isMixedGroup={isMixedGroup}
                  />
                );
              })}
            </div>
          </div>
        )}
      </div>

      {contextMenu}
      {confirmationDialog}
    </div>
  );
}
