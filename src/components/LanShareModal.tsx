import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Copy, Loader2, Smartphone, X } from "lucide-react";

interface LanFileShareInfo {
  share_id: string;
  filename: string;
  size_bytes: number;
  host: string;
  port: number;
  direct_url: string;
  app_uri: string;
  qr_svg: string;
  expires_at: number;
  download_count: number;
}

interface LanShareModalProps {
  filepath: string;
  title: string;
  onClose: () => void;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function LanShareModal({ filepath, title, onClose }: LanShareModalProps) {
  const [info, setInfo] = useState<LanFileShareInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let active = true;
    void invoke<LanFileShareInfo>("start_lan_file_share", { filepath })
      .then((res) => {
        if (active) setInfo(res);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : String(err));
      });

    const timer = window.setInterval(() => {
      void invoke<LanFileShareInfo | null>("get_lan_file_share_status")
        .then((res) => {
          if (active && res) setInfo(res);
        })
        .catch(() => undefined);
    }, 1500);

    return () => {
      active = false;
      window.clearInterval(timer);
      void invoke("stop_lan_file_share").catch(() => undefined);
    };
  }, [filepath]);

  const copyUrl = async () => {
    if (!info) return;
    await navigator.clipboard.writeText(info.direct_url);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md overflow-hidden rounded-2xl border bg-card p-5 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-primary/10 text-primary">
              <Smartphone size={16} />
            </div>
            <div>
              <h3 className="text-sm font-semibold text-foreground">局域网扫码传到手机</h3>
              <p className="max-w-[260px] truncate text-[11px] text-muted-foreground">{title}</p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
            aria-label="关闭"
          >
            <X size={16} />
          </button>
        </div>

        <div className="mt-4 flex flex-col items-center">
          {error ? (
            <p className="rounded-xl bg-destructive/10 px-3 py-2 text-xs text-destructive">
              {error}
            </p>
          ) : !info ? (
            <div className="flex items-center gap-2 py-12 text-xs text-muted-foreground">
              <Loader2 size={15} className="animate-spin" />
              正在启动局域网高速通道…
            </div>
          ) : (
            <>
              <div
                className="overflow-hidden rounded-2xl border bg-white p-3 shadow-sm"
                dangerouslySetInnerHTML={{ __html: info.qr_svg }}
              />
              <p className="mt-3 text-center text-xs text-muted-foreground">
                请确保手机与电脑连接在同一 Wi-Fi，使用手机相机或 SuperDownloader 移动端扫码直接下载（{formatSize(info.size_bytes)}）。
              </p>
              <div className="mt-3 flex w-full items-center gap-1.5 rounded-lg border bg-muted/30 px-2.5 py-1.5">
                <span className="min-w-0 flex-1 truncate font-mono text-[11px] text-foreground">
                  {info.direct_url}
                </span>
                <button
                  type="button"
                  onClick={() => void copyUrl()}
                  className="inline-flex shrink-0 items-center gap-1 rounded-md border bg-background px-2 py-1 text-[11px] hover:bg-accent"
                >
                  {copied ? <Check size={12} /> : <Copy size={12} />}
                  {copied ? "已复制" : "复制"}
                </button>
              </div>
              <p className="mt-2 text-[11px] text-muted-foreground">
                已传输次数：{info.download_count} · 关闭窗口即自动销毁临时链接
              </p>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
