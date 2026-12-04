import { useMemo } from "react";
import { DownloadCloud } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { groupTasks } from "@/lib/taskGroups";
import { TaskItem } from "./TaskItem";
import { TaskGroupItem } from "./TaskGroupItem";
import { ClearInvalidRecordsButton } from "./ClearInvalidRecordsButton";

export function TaskList() {
  const { tasks } = useDownloadStore();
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
          暂无下载任务
        </p>
        <p className="mt-1.5 max-w-sm text-xs leading-relaxed text-muted-foreground">
          粘贴链接开始下载，支持 YouTube、B站、Instagram、X 等网站
        </p>
      </div>
    );
  }

  const activeCount = mediaTasks.filter(
    (t) => t.status === "Downloading" || t.status === "Pending"
  ).length;

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2 px-1">
        <h2 className="text-sm font-medium text-muted-foreground">
          下载任务 ({entries.length}
          {entries.length !== mediaTasks.length ? ` 组 · 共 ${mediaTasks.length} 项` : ""})
        </h2>
        <div className="flex flex-wrap items-center gap-3">
          <span className="text-xs text-muted-foreground">
            {activeCount} 个进行中
          </span>
          <ClearInvalidRecordsButton />
        </div>
      </div>
      {entries.map((entry) =>
        entry.kind === "group" ? (
          <TaskGroupItem key={entry.group.id} group={entry.group} />
        ) : (
          <TaskItem key={entry.task.id} task={entry.task} />
        )
      )}
    </div>
  );
}
