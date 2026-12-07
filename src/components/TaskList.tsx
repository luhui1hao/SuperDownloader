import { useMemo, useState } from "react";
import { DownloadCloud, Loader2, RotateCcw, XCircle } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { groupTasks } from "@/lib/taskGroups";
import { useT } from "@/lib/i18n";
import { TaskItem } from "./TaskItem";
import { TaskGroupItem } from "./TaskGroupItem";
import { ClearInvalidRecordsButton } from "./ClearInvalidRecordsButton";
import { useConfirmation } from "./ConfirmationDialog";

export function TaskList() {
  const { t } = useT();
  const { tasks, retryAllFailedTasks, cancelAllActiveMediaTasks } = useDownloadStore();
  const [pendingBulk, setPendingBulk] = useState<"retry" | "cancel" | null>(null);
  const { confirmAction, confirmationDialog } = useConfirmation();

  const mediaTasks = useMemo(
    () =>
      tasks.filter(
        (task) => task.task_type === "Video" || task.task_type === "Image"
      ),
    [tasks]
  );
  const entries = useMemo(() => groupTasks(mediaTasks), [mediaTasks]);

  if (mediaTasks.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-border/90 bg-card/50 px-6 py-16 text-center">
        <div className="mb-4 flex h-12 w-12 items-center justify-center rounded-2xl bg-secondary text-muted-foreground">
          <DownloadCloud size={24} strokeWidth={1.6} />
        </div>
        <p className="font-editorial text-base font-medium text-foreground">
          {t("tasks.emptyTitle")}
        </p>
        <p className="mt-1.5 max-w-sm text-xs leading-relaxed text-muted-foreground">
          {t("tasks.emptySubtitle")}
        </p>
      </div>
    );
  }

  const activeCount = mediaTasks.filter(
    (t) => t.status === "Downloading" || t.status === "Pending"
  ).length;
  const failedCount = mediaTasks.filter(
    (t) => t.status === "Failed" || t.status === "Cancelled"
  ).length;

  const handleRetryFailed = async () => {
    if (pendingBulk || failedCount === 0) return;
    setPendingBulk("retry");
    try {
      await retryAllFailedTasks("media");
    } finally {
      setPendingBulk(null);
    }
  };

  const handleCancelAll = async () => {
    if (pendingBulk || activeCount === 0) return;
    setPendingBulk("cancel");
    try {
      await cancelAllActiveMediaTasks();
    } finally {
      setPendingBulk(null);
    }
  };

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2 px-1">
        <h2 className="text-sm font-medium text-muted-foreground">
          {t("tasks.title")} ({entries.length}
          {entries.length !== mediaTasks.length ? ` · ${mediaTasks.length}` : ""})
        </h2>
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-xs text-muted-foreground">
            {t("tasks.activeCount", { count: activeCount })}
          </span>
          {failedCount > 0 && (
            <button
              type="button"
              onClick={() => void handleRetryFailed()}
              disabled={pendingBulk !== null}
              className="inline-flex h-7 items-center gap-1 rounded-md border bg-card px-2 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-50"
            >
              {pendingBulk === "retry" ? (
                <Loader2 size={12} className="animate-spin" />
              ) : (
                <RotateCcw size={12} />
              )}
              {t("tasks.retryFailed", { count: failedCount })}
            </button>
          )}
          {activeCount > 0 && (
            <button
              type="button"
              onClick={() =>
                confirmAction({
                  title: "取消全部进行中的任务？",
                  description: `将停止当前 ${activeCount} 个等待中或下载中的视频/图片任务。`,
                  confirmLabel: t("tasks.cancelAll"),
                  onConfirm: () => void handleCancelAll(),
                })
              }
              disabled={pendingBulk !== null}
              className="inline-flex h-7 items-center gap-1 rounded-md border bg-card px-2 text-xs font-medium text-muted-foreground transition-colors hover:border-destructive/30 hover:bg-destructive/10 hover:text-destructive disabled:opacity-50"
            >
              {pendingBulk === "cancel" ? (
                <Loader2 size={12} className="animate-spin" />
              ) : (
                <XCircle size={12} />
              )}
              {t("tasks.cancelAll")}
            </button>
          )}
          <ClearInvalidRecordsButton disabled={pendingBulk !== null} />
        </div>
      </div>
      {entries.map((entry) =>
        entry.kind === "group" ? (
          <TaskGroupItem key={entry.group.id} group={entry.group} />
        ) : (
          <TaskItem key={entry.task.id} task={entry.task} />
        )
      )}
      {confirmationDialog}
    </div>
  );
}
