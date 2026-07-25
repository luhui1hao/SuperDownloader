import { CheckCircle2, XCircle, X, Loader2, Clock, AlertTriangle, RotateCcw, FolderOpen } from "lucide-react";
import { DownloadTask, useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

function StatusIcon({ status }: { status: DownloadTask["status"] }) {
  const iconMap: Record<string, React.ReactNode> = {
    Completed: <CheckCircle2 size={16} className="text-success" />,
    Failed: <XCircle size={16} className="text-destructive" />,
    Cancelled: <X size={16} className="text-muted-foreground" />,
    Downloading: <Loader2 size={16} className="animate-spin text-primary" />,
    Pending: <Clock size={16} className="text-muted-foreground" />,
    Paused: <Clock size={16} className="text-warning" />,
  };
  return (
    <span className="flex h-4 w-4 shrink-0 items-center justify-center">
      {iconMap[status] || <Clock size={16} className="text-muted-foreground" />}
    </span>
  );
}

function StatusBadge({ status }: { status: DownloadTask["status"] }) {
  const styles: Record<string, string> = {
    Completed: "bg-success/10 text-success",
    Failed: "bg-destructive/10 text-destructive",
    Cancelled: "bg-muted text-muted-foreground",
    Downloading: "bg-primary/10 text-primary",
    Paused: "bg-warning/10 text-warning",
    Pending: "bg-muted text-muted-foreground",
  };

  const labels: Record<string, string> = {
    Completed: "已完成",
    Failed: "失败",
    Cancelled: "已取消",
    Downloading: "下载中",
    Paused: "已暂停",
    Pending: "等待中",
  };

  return (
    <span
      className={cn(
        "rounded-full px-2 py-0.5 text-xs font-medium",
        styles[status] || styles.Pending
      )}
    >
      {labels[status] || status}
    </span>
  );
}

export function TaskItem({ task }: { task: DownloadTask }) {
  const { cancelDownload, retryDownload } = useDownloadStore();
  const platform = detectPlatform(task.url);

  return (
    <div className="group rounded-xl border bg-card p-3 transition-all hover:shadow-sm">
      <div className="flex items-center gap-3">
        {/* Thumbnail or platform icon */}
        {task.thumbnail ? (
          <img
            src={task.thumbnail}
            alt=""
            className="h-12 w-20 shrink-0 rounded-lg object-cover"
          />
        ) : (
          <div
            className="flex h-12 w-20 shrink-0 items-center justify-center rounded-lg text-lg"
            style={{ backgroundColor: platform.color + "20" }}
          >
            {platform.icon}
          </div>
        )}

        {/* Info */}
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <StatusIcon status={task.status} />
            <p className="truncate text-sm font-medium">{task.title || task.url}</p>
          </div>

          {/* Progress bar */}
          {(task.status === "Downloading" || task.status === "Pending") && (
            <div className="mt-2">
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-secondary">
                <div
                  className="h-full rounded-full bg-primary transition-all duration-300"
                  style={{ width: `${task.progress}%` }}
                />
              </div>
              <div className="mt-1 flex items-center justify-between text-xs text-muted-foreground">
                <span>{task.progress.toFixed(1)}%</span>
                <span className="flex items-center gap-2">
                  {task.speed && <span>{task.speed}</span>}
                  {task.eta && <span>剩余 {task.eta}</span>}
                </span>
              </div>
            </div>
          )}

          {/* Error message */}
          {task.status === "Failed" && task.error && (
            <p className="mt-1 flex items-center gap-1 text-xs text-destructive">
              <AlertTriangle size={12} />
              {task.error}
            </p>
          )}

          {/* Completed filepath - clickable to open folder */}
          {task.status === "Completed" && task.filepath && (
            <button
              onClick={() => {
                revealItemInDir(task.filepath!);
              }}
              className="mt-1 flex items-center gap-1 truncate text-xs text-primary/80 hover:text-primary hover:underline"
              title="在资源管理器中显示"
            >
              <FolderOpen size={12} className="shrink-0" />
              <span className="truncate">{task.filepath}</span>
            </button>
          )}
        </div>

        {/* Actions */}
        <div className="flex shrink-0 items-center gap-2">
          <StatusBadge status={task.status} />
          {task.status === "Downloading" && (
            <button
              onClick={() => cancelDownload(task.id)}
              className="rounded-md p-1.5 text-muted-foreground opacity-0 transition-all hover:bg-destructive/10 hover:text-destructive group-hover:opacity-100"
              title="取消下载"
            >
              <X size={14} />
            </button>
          )}
          {(task.status === "Failed" || task.status === "Cancelled") && (
            <button
              onClick={() => retryDownload(task.id)}
              className="rounded-md p-1.5 text-muted-foreground opacity-0 transition-all hover:bg-primary/10 hover:text-primary group-hover:opacity-100"
              title="重试"
            >
              <RotateCcw size={14} />
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
