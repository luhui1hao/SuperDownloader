import type { DownloadTask } from "@/stores/downloadStore";

export type HistoryTaskTypeFilter = "all" | DownloadTask["task_type"];
export type HistoryTaskStatusFilter =
  | "all"
  | Extract<DownloadTask["status"], "Completed" | "Failed" | "Cancelled">;

export interface HistoryTaskFilters {
  query: string;
  type: HistoryTaskTypeFilter;
  status: HistoryTaskStatusFilter;
}

const TERMINAL_STATUSES = new Set<DownloadTask["status"]>([
  "Completed",
  "Failed",
  "Cancelled",
]);

export function isTerminalTask(task: DownloadTask): boolean {
  return TERMINAL_STATUSES.has(task.status);
}

export function isInvalidTask(task: DownloadTask): boolean {
  return task.status === "Failed" || task.status === "Cancelled" ||
    (task.status === "Completed" && task.file_missing === true);
}

export function filterHistoryTasks(
  tasks: DownloadTask[],
  filters: HistoryTaskFilters
): DownloadTask[] {
  const query = filters.query.trim().toLowerCase();

  return tasks.filter((task) => {
    if (!isTerminalTask(task)) return false;
    if (filters.type !== "all" && task.task_type !== filters.type) return false;
    if (filters.status !== "all" && task.status !== filters.status) return false;
    if (!query) return true;

    return [
      task.title,
      task.url,
      task.filepath,
      task.group_title,
      task.group_url,
      task.group_dir,
    ]
      .filter((value): value is string => Boolean(value))
      .some((value) => value.toLowerCase().includes(query));
  });
}

export function historyTaskCounts(tasks: DownloadTask[]) {
  const counts = {
    total: 0,
    byType: { Video: 0, Image: 0, File: 0, Torrent: 0 },
    byStatus: { Completed: 0, Failed: 0, Cancelled: 0 },
  };

  for (const task of tasks) {
    if (!isTerminalTask(task)) continue;
    counts.total += 1;
    counts.byType[task.task_type] += 1;
    counts.byStatus[task.status as keyof typeof counts.byStatus] += 1;
  }

  return counts;
}
