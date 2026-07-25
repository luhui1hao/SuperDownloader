import { History as HistoryIcon } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { TaskItem } from "./TaskItem";

export function History() {
  const { tasks } = useDownloadStore();
  const historyTasks = tasks.filter(
    (task) =>
      task.status === "Completed" ||
      task.status === "Failed" ||
      task.status === "Cancelled"
  );

  if (historyTasks.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center py-16 text-muted-foreground">
        <HistoryIcon size={48} strokeWidth={1} className="mb-4 opacity-40" />
        <p className="text-sm">暂无下载记录</p>
        <p className="mt-1 text-xs opacity-60">完成的任务会显示在这里</p>
      </div>
    );
  }

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between px-1">
        <h2 className="text-sm font-medium text-muted-foreground">
          下载历史 ({historyTasks.length})
        </h2>
      </div>
      {historyTasks.map((task) => (
        <TaskItem key={task.id} task={task} />
      ))}
    </div>
  );
}
