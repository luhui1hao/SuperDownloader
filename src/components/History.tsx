import { useMemo, useState } from "react";
import {
  Download,
  History as HistoryIcon,
  Loader2,
  Search,
  Trash2,
  X,
} from "lucide-react";
import {
  filterHistoryTasks,
  historyTaskCounts,
  type HistoryTaskStatusFilter,
  type HistoryTaskTypeFilter,
} from "@/lib/taskFilters";
import { cn } from "@/lib/utils";
import { groupTasks } from "@/lib/taskGroups";
import { useDownloadStore } from "@/stores/downloadStore";
import { useT } from "@/lib/i18n";
import { TaskItem } from "./TaskItem";
import { TaskGroupItem } from "./TaskGroupItem";
import { ClearInvalidRecordsButton } from "./ClearInvalidRecordsButton";
import { useConfirmation } from "./ConfirmationDialog";

const TYPE_FILTERS: ReadonlyArray<{
  value: HistoryTaskTypeFilter;
  label: string;
}> = [
  { value: "all", label: "全部" },
  { value: "Video", label: "视频" },
  { value: "Image", label: "图片" },
  { value: "File", label: "文件" },
  { value: "Torrent", label: "BT" },
];

const STATUS_FILTERS: ReadonlyArray<{
  value: HistoryTaskStatusFilter;
  label: string;
}> = [
  { value: "all", label: "全部状态" },
  { value: "Completed", label: "已完成" },
  { value: "Failed", label: "失败" },
  { value: "Cancelled", label: "已取消" },
];

export function History() {
  const { t } = useT();
  const { tasks, clearHistory } = useDownloadStore();
  const [query, setQuery] = useState("");
  const [typeFilter, setTypeFilter] =
    useState<HistoryTaskTypeFilter>("all");
  const [statusFilter, setStatusFilter] =
    useState<HistoryTaskStatusFilter>("all");
  const [isClearing, setIsClearing] = useState(false);
  const [clearError, setClearError] = useState<string | null>(null);
  const { confirmAction, confirmationDialog } = useConfirmation();

  const counts = useMemo(() => historyTaskCounts(tasks), [tasks]);
  const historyTasks = useMemo(
    () =>
      filterHistoryTasks(tasks, {
        query,
        type: typeFilter,
        status: statusFilter,
      }),
    [query, statusFilter, tasks, typeFilter]
  );
  const historyEntries = useMemo(
    () => groupTasks(historyTasks),
    [historyTasks]
  );
  const hasSearchQuery = query.trim() !== "";
  const hasFilters =
    hasSearchQuery || typeFilter !== "all" || statusFilter !== "all";

  const resetFilters = () => {
    setQuery("");
    setTypeFilter("all");
    setStatusFilter("all");
  };

  const handleClearHistory = async (deleteFiles: boolean) => {
    if (isClearing || counts.total === 0) return;
    setIsClearing(true);
    setClearError(null);
    try {
      await clearHistory(deleteFiles);
      resetFilters();
    } catch (error) {
      setClearError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsClearing(false);
    }
  };

  const handleExportManifest = () => {
    const lines = historyTasks.map(
      (item) =>
        `${item.title}\t${item.status}\t${item.url}\t${item.filepath ?? ""}`
    );
    const blob = new Blob([lines.join("\n")], {
      type: "text/plain;charset=utf-8",
    });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = `superdownloader-history-${new Date().toISOString().slice(0, 10)}.txt`;
    link.click();
    URL.revokeObjectURL(url);
  };

  if (counts.total === 0) {
    return (
      <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-border/90 bg-card/50 px-6 py-16 text-center">
        <div className="mb-4 flex h-12 w-12 items-center justify-center rounded-2xl bg-secondary text-muted-foreground">
          <HistoryIcon size={24} strokeWidth={1.6} />
        </div>
        <p className="font-editorial text-base font-medium text-foreground">{t("history.emptyTitle")}</p>
        <p className="mt-1.5 text-xs text-muted-foreground">{t("history.emptySubtitle")}</p>
      </div>
    );
  }

  const typeCount = (value: HistoryTaskTypeFilter) =>
    value === "all" ? counts.total : counts.byType[value];
  const statusCount = (value: HistoryTaskStatusFilter) =>
    value === "all" ? counts.total : counts.byStatus[value];

  return (
    <div className="space-y-3.5">
      <section className="rounded-2xl border bg-card p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-2.5">
            <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
              <HistoryIcon size={16} />
            </div>
            <div className="min-w-0">
              <h2 className="text-sm font-semibold">{t("history.title")}</h2>
              <p className="text-xs text-muted-foreground">
                共 {counts.total} 条 · 当前显示 {historyTasks.length} 条
              </p>
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={handleExportManifest}
              disabled={historyTasks.length === 0}
              className="flex h-8 shrink-0 items-center gap-1.5 rounded-md border bg-background px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-accent disabled:opacity-40"
              title="导出当前筛选结果的下载清单"
            >
              <Download size={13} />
              导出清单
            </button>
            <ClearInvalidRecordsButton disabled={isClearing} />
            <button
              type="button"
              onClick={() => {
                const deletableFileCount = tasks.filter(
                  (task) =>
                    (task.status === "Completed" && !task.file_missing) ||
                    ((task.status === "Failed" || task.status === "Cancelled") &&
                      Boolean(task.filepath && !task.file_missing))
                ).length;
                confirmAction({
                  title: "清空下载历史？",
                  description:
                    "已完成、失败和已取消的记录将被移除。默认保留已下载的本地文件，进行中和已暂停的任务不受影响。",
                  confirmLabel: "清空历史",
                  checkbox:
                    deletableFileCount > 0
                      ? {
                          label: `同时删除本地原文件（${deletableFileCount} 个）`,
                          hint: "勾选后将从磁盘永久删除这些记录对应的本地原文件，无法恢复。",
                          checkedDescription:
                            "已完成、失败和已取消的记录将被移除，并永久删除对应的本地原文件。进行中和已暂停的任务不受影响。",
                          checkedConfirmLabel: "清空并删除文件",
                        }
                      : undefined,
                  onConfirm: (deleteFiles) => void handleClearHistory(deleteFiles),
                });
              }}
              disabled={isClearing}
              className="flex h-8 shrink-0 items-center gap-1.5 rounded-md px-2.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-destructive/10 hover:text-destructive disabled:cursor-not-allowed disabled:opacity-50"
              title="清空所有已完成、失败和已取消的记录"
            >
              {isClearing ? (
                <Loader2 size={14} className="animate-spin" />
              ) : (
                <Trash2 size={14} />
              )}
              {isClearing ? "正在清理" : "清空历史"}
            </button>
          </div>
        </div>

        <div className="mt-3 space-y-2.5 border-t pt-3">
          <div className="relative">
            <Search
              size={15}
              className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground"
            />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("history.searchPlaceholder")}
              aria-label="搜索下载历史"
              className="h-9 w-full rounded-md border bg-background pl-9 pr-9 text-sm outline-none transition-colors placeholder:text-muted-foreground/60 focus:border-primary focus:ring-2 focus:ring-primary/20"
            />
            {query && (
              <button
                type="button"
                onClick={() => setQuery("")}
                aria-label="清除搜索"
                title="清除搜索"
                className="absolute right-1.5 top-1/2 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
              >
                <X size={13} />
              </button>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <FilterGroup label="任务类型">
              {TYPE_FILTERS.map((filter) => (
                <FilterButton
                  key={filter.value}
                  active={typeFilter === filter.value}
                  onClick={() => setTypeFilter(filter.value)}
                >
                  {filter.label}
                  <span className="opacity-60">{typeCount(filter.value)}</span>
                </FilterButton>
              ))}
            </FilterGroup>

            <FilterGroup label="任务状态">
              {STATUS_FILTERS.map((filter) => (
                <FilterButton
                  key={filter.value}
                  active={statusFilter === filter.value}
                  onClick={() => setStatusFilter(filter.value)}
                >
                  {filter.label}
                  <span className="opacity-60">{statusCount(filter.value)}</span>
                </FilterButton>
              ))}
            </FilterGroup>
          </div>
        </div>

        {clearError && (
          <p className="mt-2 text-xs text-destructive" role="alert">
            清理失败：{clearError}
          </p>
        )}
      </section>

      {historyTasks.length === 0 ? (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed py-12 text-center text-muted-foreground">
          <Search size={32} strokeWidth={1.25} className="mb-3 opacity-45" />
          <p className="text-sm">没有符合条件的记录</p>
          <button
            type="button"
            onClick={resetFilters}
            disabled={!hasFilters}
            className="mt-2 text-xs font-medium text-primary hover:underline disabled:opacity-50"
          >
            重置筛选
          </button>
        </div>
      ) : (
        <div className="space-y-2">
          {historyEntries.map((entry) =>
            entry.kind === "group" ? (
              <TaskGroupItem
                key={entry.group.id}
                group={entry.group}
                forceExpanded={hasSearchQuery}
              />
            ) : (
              <TaskItem key={entry.task.id} task={entry.task} />
            )
          )}
        </div>
      )}
      {confirmationDialog}
    </div>
  );
}

function FilterGroup({
  label,
  children,
}: {
  label: string;
  children: React.ReactNode;
}) {
  return (
    <div
      role="group"
      aria-label={label}
      className="flex items-center gap-0.5 rounded-[10px] bg-secondary p-[3px]"
    >
      {children}
    </div>
  );
}

function FilterButton({
  active,
  onClick,
  children,
}: {
  active: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-pressed={active}
      onClick={onClick}
      className={cn(
        "flex h-7 items-center gap-1 rounded-[7px] px-2.5 text-xs transition-colors",
        active
          ? "bg-card font-medium text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.08)]"
          : "text-muted-foreground hover:text-foreground"
      )}
    >
      {children}
    </button>
  );
}
