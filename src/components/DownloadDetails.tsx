import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown } from "lucide-react";
import { cn, formatBytes } from "@/lib/utils";
import type { DownloadTask } from "@/stores/downloadStore";

interface FileDetails {
  filepath: string | null;
  extension: string | null;
  size_bytes: number | null;
  is_directory: boolean;
  file_state: "available" | "missing" | "unreadable";
  completed_at: number | null;
  modified_at: number | null;
}

const dateFormat = new Intl.DateTimeFormat("zh-CN", {
  dateStyle: "medium",
  timeStyle: "medium",
});

function Detail({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="min-w-0">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="mt-0.5 wrap-anywhere text-sm tabular-nums">{children}</dd>
    </div>
  );
}

function timestamp(value: number | null) {
  const date = new Date(value ?? 0);
  if (!value || !Number.isFinite(date.getTime())) return "未记录";
  return <time dateTime={date.toISOString()}>{dateFormat.format(date)}</time>;
}

export function DownloadDetailsButton({
  controls,
  expanded,
  onClick,
}: {
  controls: string;
  expanded: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-controls={controls}
      aria-expanded={expanded}
      onClick={onClick}
      className="group/details flex h-8 shrink-0 touch-manipulation items-center gap-1 whitespace-nowrap rounded-md px-2 text-xs font-medium text-primary hover:bg-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring aria-expanded:bg-accent"
    >
      详情
      <ChevronDown size={13} aria-hidden="true" className="group-aria-expanded/details:rotate-180" />
    </button>
  );
}

export function DownloadDetails({
  task,
  id,
  expanded,
}: {
  task: DownloadTask;
  id: string;
  expanded: boolean;
}) {
  return (
    <div id={id} hidden={!expanded}>
      {expanded && <FileDetailsPanel key={task.id} task={task} />}
    </div>
  );
}

function FileDetailsPanel({ task }: { task: DownloadTask }) {
  const [result, setResult] = useState<FileDetails | "error" | null>(null);

  useEffect(() => {
    let current = true;
    invoke<FileDetails>("get_download_details", { taskId: task.id }).then(
      (details) => {
        if (current) setResult(details);
      },
      () => {
        if (current) setResult("error");
      }
    );
    return () => {
      current = false;
    };
  }, [task.id]);

  const details = result === "error" ? null : result;
  const format = details?.is_directory ? "文件夹" : details?.extension?.toUpperCase();
  const size = details?.size_bytes;
  const savePath = details?.filepath ?? task.filepath;

  return (
    <div className="mt-3 flex flex-col gap-3 border-t px-1 pt-3">
      <div
        role="status"
        className={cn(
          "text-xs text-muted-foreground",
          details?.file_state === "available" && "sr-only",
        )}
      >
        {result === null && "正在读取文件详情…"}
        {result === "error" && "无法读取文件详情，收起后可重新打开。"}
        {details?.file_state === "missing" && "找不到本地文件，可能已移动或删除。"}
        {details?.file_state === "unreadable" && "无法访问保存位置，请检查磁盘和文件权限。"}
        {details?.file_state === "available" && "文件详情已加载"}
      </div>
      <dl className="grid gap-x-5 gap-y-3 min-[420px]:grid-cols-2 sm:grid-cols-3">
        {details && (
          <>
            <Detail label="格式">{format ?? "未知"}</Detail>
            <Detail label={task.task_type === "Torrent" ? "下载大小" : "文件大小"}>
              {size == null ? "未知" : formatBytes(size).replace(" ", "\u00a0")}
            </Detail>
          </>
        )}
        <Detail label="创建时间">{timestamp(task.created_at)}</Detail>
        {details && <Detail label="完成时间">{timestamp(details.completed_at)}</Detail>}
        {details?.modified_at != null && (
          <Detail label="文件修改时间">{timestamp(details.modified_at)}</Detail>
        )}
        <div className="col-span-full">
          <dt className="text-xs text-muted-foreground">保存位置</dt>
          <dd className="mt-0.5 select-text wrap-anywhere text-sm">{savePath || "未记录"}</dd>
        </div>
      </dl>
    </div>
  );
}
