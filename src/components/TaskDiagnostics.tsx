import { useEffect, useState } from "react";
import { Bug, Check, Copy, Loader2 } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { writeClipboardText } from "@/lib/clipboard";
import { useT } from "@/lib/i18n";
import { cn } from "@/lib/utils";

export function TaskDiagnosticsButton({
  expanded,
  controls,
  onClick,
}: {
  expanded: boolean;
  controls: string;
  onClick: () => void;
}) {
  const { t } = useT();
  return (
    <button
      type="button"
      aria-expanded={expanded}
      aria-controls={controls}
      title={t("diag.button")}
      aria-label={t("diag.button")}
      onClick={onClick}
      className={cn(
        "flex h-7 w-7 shrink-0 items-center justify-center rounded-md transition-colors",
        expanded
          ? "bg-destructive/10 text-destructive"
          : "text-muted-foreground hover:bg-accent hover:text-foreground"
      )}
    >
      <Bug size={14} />
    </button>
  );
}

export function TaskDiagnosticsPanel({
  taskId,
  id,
  expanded,
}: {
  taskId: string;
  id: string;
  expanded: boolean;
}) {
  const { t } = useT();
  const { getTaskDiagnostics } = useDownloadStore();
  const [report, setReport] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!expanded || report !== null || loading) return;
    let active = true;
    setLoading(true);
    setLoadError(null);
    void getTaskDiagnostics(taskId)
      .then((text) => {
        if (active) setReport(text);
      })
      .catch((error) => {
        if (active) {
          setLoadError(error instanceof Error ? error.message : String(error));
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [expanded, getTaskDiagnostics, loading, report, taskId]);

  if (!expanded) return null;

  const handleCopy = async () => {
    if (!report) return;
    try {
      await writeClipboardText(report);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      // Ignore clipboard write errors
    }
  };

  return (
    <div
      id={id}
      className="mt-3 rounded-xl border border-destructive/25 bg-background/70 p-3 text-xs"
    >
      <div className="flex items-center justify-between gap-2">
        <span className="font-medium text-foreground">{t("diag.title")}</span>
        <button
          type="button"
          onClick={() => void handleCopy()}
          disabled={!report}
          className="inline-flex h-7 items-center gap-1.5 rounded-md border bg-card px-2 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-40"
        >
          {copied ? (
            <>
              <Check size={12} className="text-success" />
              {t("diag.copied")}
            </>
          ) : (
            <>
              <Copy size={12} />
              {t("diag.copy")}
            </>
          )}
        </button>
      </div>

      {loading ? (
        <div className="mt-2 flex items-center gap-1.5 text-muted-foreground">
          <Loader2 size={13} className="animate-spin" />
          <span>{t("diag.loading")}</span>
        </div>
      ) : loadError ? (
        <p className="mt-2 text-destructive">{loadError}</p>
      ) : (
        <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-secondary/70 p-2.5 font-mono text-[11px] leading-relaxed text-foreground">
          {report}
        </pre>
      )}
    </div>
  );
}
