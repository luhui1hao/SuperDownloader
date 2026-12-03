import type { DownloadTask } from "@/stores/downloadStore";

export type TaskGroupStatus =
  | "Downloading"
  | "Pending"
  | "Completed"
  | "PartialFailed"
  | "Failed"
  | "Cancelled";

export interface TaskGroup {
  id: string;
  title: string;
  url: string;
  dir: string | null;
  thumbnail: string | null;
  tasks: DownloadTask[];
  totalCount: number;
  completedCount: number;
  downloadingCount: number;
  pendingCount: number;
  failedCount: number;
  cancelledCount: number;
  activeCount: number;
  missingCount: number;
  hasVideo: boolean;
  hasImage: boolean;
  overallProgress: number;
  status: TaskGroupStatus;
  createdAt: number;
}

export type TaskListEntry =
  | { kind: "single"; task: DownloadTask; sortTime: number }
  | { kind: "group"; group: TaskGroup; sortTime: number };

function childOrder(task: DownloadTask): number {
  return task.group_index ?? task.playlist_index ?? Number.MAX_SAFE_INTEGER;
}

function summarizeGroup(id: string, rawTasks: DownloadTask[]): TaskGroup {
  const tasks = [...rawTasks].sort((left, right) => {
    const orderDiff = childOrder(left) - childOrder(right);
    if (orderDiff !== 0) return orderDiff;
    return left.created_at - right.created_at || left.id.localeCompare(right.id);
  });

  let completedCount = 0;
  let downloadingCount = 0;
  let pendingCount = 0;
  let failedCount = 0;
  let cancelledCount = 0;
  let activeCount = 0;
  let missingCount = 0;
  let hasVideo = false;
  let hasImage = false;
  let progressSum = 0;
  let createdAt = 0;

  for (const task of tasks) {
    createdAt = Math.max(createdAt, task.created_at);
    if (task.task_type === "Video") hasVideo = true;
    if (task.task_type === "Image") hasImage = true;

    switch (task.status) {
      case "Completed":
        completedCount += 1;
        progressSum += 100;
        if (task.file_missing) missingCount += 1;
        break;
      case "Downloading":
        downloadingCount += 1;
        activeCount += 1;
        progressSum += Math.min(Math.max(task.progress, 0), 99.9);
        break;
      case "Pending":
        pendingCount += 1;
        activeCount += 1;
        break;
      case "Paused":
        activeCount += 1;
        progressSum += Math.min(Math.max(task.progress, 0), 99.9);
        break;
      case "Failed":
        failedCount += 1;
        break;
      case "Cancelled":
        cancelledCount += 1;
        break;
    }
  }

  const totalCount = tasks.length;
  const overallProgress =
    totalCount > 0 ? Math.min(100, progressSum / totalCount) : 0;

  let status: TaskGroupStatus;
  if (downloadingCount > 0) {
    status = "Downloading";
  } else if (pendingCount > 0 || activeCount > 0) {
    status = completedCount > 0 ? "Downloading" : "Pending";
  } else if (completedCount === totalCount) {
    status = "Completed";
  } else if (completedCount > 0 && (failedCount > 0 || cancelledCount > 0)) {
    status = "PartialFailed";
  } else if (failedCount > 0) {
    status = "Failed";
  } else {
    status = "Cancelled";
  }

  const first = tasks[0];
  const title =
    tasks.find((task) => task.group_title)?.group_title ||
    first.title ||
    first.url;
  const url = tasks.find((task) => task.group_url)?.group_url || first.url;
  const dir = tasks.find((task) => task.group_dir)?.group_dir ?? null;
  const thumbnail = tasks.find((task) => task.thumbnail)?.thumbnail ?? null;

  return {
    id,
    title,
    url,
    dir,
    thumbnail,
    tasks,
    totalCount,
    completedCount,
    downloadingCount,
    pendingCount,
    failedCount,
    cancelledCount,
    activeCount,
    missingCount,
    hasVideo,
    hasImage,
    overallProgress,
    status,
    createdAt,
  };
}

export function groupTasks(tasks: DownloadTask[]): TaskListEntry[] {
  const grouped = new Map<string, DownloadTask[]>();
  const entries: TaskListEntry[] = [];

  for (const task of tasks) {
    const groupId = task.group_id?.trim();
    if (!groupId) {
      entries.push({ kind: "single", task, sortTime: task.created_at });
      continue;
    }
    const existing = grouped.get(groupId);
    if (existing) {
      existing.push(task);
    } else {
      grouped.set(groupId, [task]);
    }
  }

  for (const [groupId, groupTasksList] of grouped.entries()) {
    if (groupTasksList.length === 1) {
      const only = groupTasksList[0];
      entries.push({ kind: "single", task: only, sortTime: only.created_at });
      continue;
    }
    const group = summarizeGroup(groupId, groupTasksList);
    entries.push({ kind: "group", group, sortTime: group.createdAt });
  }

  entries.sort((left, right) => right.sortTime - left.sortTime);
  return entries;
}

export function extractBasename(filepath: string): string {
  const trimmed = filepath.replace(/[\\/]+$/, "");
  const lastSep = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  return lastSep >= 0 ? trimmed.slice(lastSep + 1) : trimmed;
}
