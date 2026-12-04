import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { ListX, Loader2, X } from "lucide-react";
import { isInvalidTask } from "@/lib/taskFilters";
import { useDownloadStore } from "@/stores/downloadStore";
import { useConfirmation } from "./ConfirmationDialog";

export function ClearInvalidRecordsButton({ disabled = false }: { disabled?: boolean }) {
  const count = useDownloadStore((state) => state.tasks.filter(isInvalidTask).length);
  const clearInvalidRecords = useDownloadStore((state) => state.clearInvalidRecords);
  const [isClearing, setIsClearing] = useState(false);
  const { confirmAction, confirmationDialog } = useConfirmation();
  const [feedback, setFeedback] = useState<{ text: string; error: boolean } | null>(null);

  useEffect(() => {
    if (!feedback || feedback.error) return;
    const timer = window.setTimeout(() => setFeedback(null), 3500);
    return () => window.clearTimeout(timer);
  }, [feedback]);

  const clear = async () => {
    if (disabled || isClearing || count === 0) return;
    setIsClearing(true);
    setFeedback(null);
    try {
      const removed = await clearInvalidRecords();
      setFeedback({ text: `已清除 ${removed} 条失效记录`, error: false });
    } catch (error) {
      setFeedback({
        text: `清理失败：${error instanceof Error ? error.message : String(error)}`,
        error: true,
      });
    } finally {
      setIsClearing(false);
    }
  };

  return (
    <>
      <button
        type="button"
        onClick={() => confirmAction({
          title: "清除失效记录？",
          description: "失败、已取消以及本地文件已找不到的记录将被移除。现有文件会保留。",
          confirmLabel: "清除失效记录",
          onConfirm: () => void clear(),
        })}
        disabled={disabled || isClearing || count === 0}
        title="清除失败、已取消及本地文件已不存在的记录；保留有效下载和进行中的任务，不删除文件"
        className="flex h-8 w-44 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-lg border bg-card px-2.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40 disabled:cursor-not-allowed disabled:opacity-45"
      >
        {isClearing ? <Loader2 size={14} className="animate-spin" /> : <ListX size={14} />}
        {isClearing ? "正在清理…" : `清除失效记录 (${count})`}
      </button>
      {confirmationDialog}
      {feedback && createPortal(
        <div
          role={feedback.error ? "alert" : "status"}
          className={`fixed bottom-12 right-6 z-50 flex max-w-[calc(100vw-3rem)] items-start gap-3 rounded-xl border bg-card px-3.5 py-2.5 text-sm shadow-[0_8px_24px_rgba(31,29,26,0.12)] ${feedback.error ? "text-destructive" : "text-foreground"}`}
        >
          <p className="min-w-0 break-words">{feedback.text}</p>
          <button
            type="button"
            aria-label="关闭提示"
            onClick={() => setFeedback(null)}
            className="shrink-0 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40"
          >
            <X size={14} />
          </button>
        </div>,
        document.body
      )}
    </>
  );
}
