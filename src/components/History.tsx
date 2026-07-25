import { History as HistoryIcon } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform } from "@/lib/platform";
import { cn } from "@/lib/utils";

export function History() {
  const { tasks } = useDownloadStore();

  // Only show completed/failed/cancelled tasks as history
  const historyTasks = tasks.filter(
    (t) => t.status === "Completed" || t.status === "Failed" || t.status === "Cancelled"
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
      {historyTasks.map((task) => {
        const platform = detectPlatform(task.url);
        return (
          <div
            key={task.id}
            className="group flex items-center gap-3 rounded-xl border bg-card p-3 transition-all hover:shadow-sm"
          >
            {/* Platform icon */}
            <div
              className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg text-base"
              style={{ backgroundColor: platform.color + "20" }}
            >
              {platform.icon}
            </div>

            {/* Info */}
            <div className="min-w-0 flex-1">
              <p className="truncate text-sm font-medium">
                {task.title || task.url}
              </p>
              <div className="mt-0.5 flex items-center gap-2 text-xs text-muted-foreground">
                <span>{platform.name}</span>
                {task.status === "Completed" && (
                  <span className="text-success">已完成</span>
                )}
                {task.status === "Failed" && (
                  <span className="text-destructive">失败</span>
                )}
                {task.status === "Cancelled" && <span>已取消</span>}
              </div>
              {task.filepath && (
                <p className="mt-0.5 truncate text-xs text-muted-foreground/70">
                  {task.filepath}
                </p>
              )}
            </div>

            {/* Status indicator */}
            <div
              className={cn(
                "h-2 w-2 shrink-0 rounded-full",
                task.status === "Completed" && "bg-success",
                task.status === "Failed" && "bg-destructive",
                task.status === "Cancelled" && "bg-muted-foreground/40"
              )}
            />
          </div>
        );
      })}
    </div>
  );
}
