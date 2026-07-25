import { DownloadCloud } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { TaskItem } from "./TaskItem";

export function TaskList() {
  const { tasks } = useDownloadStore();

  if (tasks.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center py-16 text-muted-foreground">
        <DownloadCloud size={48} strokeWidth={1} className="mb-4 opacity-40" />
        <p className="text-sm">暂无下载任务</p>
        <p className="mt-1 text-xs opacity-60">
          粘贴链接开始下载，支持 YouTube、B站、Instagram、X 等网站
        </p>
      </div>
    );
  }

  // Sort: downloading first, then pending, then completed/failed/cancelled
  const statusOrder: Record<string, number> = {
    Downloading: 0,
    Pending: 1,
    Paused: 2,
    Completed: 3,
    Failed: 4,
    Cancelled: 5,
  };

  const sorted = [...tasks].sort(
    (a, b) => (statusOrder[a.status] ?? 9) - (statusOrder[b.status] ?? 9)
  );

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between px-1">
        <h2 className="text-sm font-medium text-muted-foreground">
          下载任务 ({tasks.length})
        </h2>
        <span className="text-xs text-muted-foreground">
          {
            tasks.filter(
              (t) => t.status === "Downloading" || t.status === "Pending"
            ).length
          } 个进行中
        </span>
      </div>
      {sorted.map((task) => (
        <TaskItem key={task.id} task={task} />
      ))}
    </div>
  );
}
