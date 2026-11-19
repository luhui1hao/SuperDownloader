import { DownloadCloud } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { TaskItem } from "./TaskItem";
import { ClearInvalidRecordsButton } from "./ClearInvalidRecordsButton";

export function TaskList() {
  const { tasks } = useDownloadStore();
  const mediaTasks = tasks.filter(
    (task) => task.task_type === "Video" || task.task_type === "Image"
  );

  if (mediaTasks.length === 0) {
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

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2 px-1">
        <h2 className="text-sm font-medium text-muted-foreground">
          下载任务 ({mediaTasks.length})
        </h2>
        <div className="flex flex-wrap items-center gap-3">
          <span className="text-xs text-muted-foreground">
            {
              mediaTasks.filter(
                (t) => t.status === "Downloading" || t.status === "Pending"
              ).length
            } 个进行中
          </span>
          <ClearInvalidRecordsButton />
        </div>
      </div>
      {mediaTasks.map((task) => (
        <TaskItem key={task.id} task={task} />
      ))}
    </div>
  );
}
