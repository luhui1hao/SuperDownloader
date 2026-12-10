import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  CloudDownload,
  CloudUpload,
  Download,
  Loader2,
  Radio,
  StopCircle,
  Upload,
} from "lucide-react";

interface LanRemotePushInfo {
  session_id: string;
  host: string;
  port: number;
  token: string;
  pair_uri: string;
  qr_svg: string;
  expires_at: number;
  received_count: number;
}

interface BackupRestoreSummary {
  subscriptions_restored: number;
  tasks_restored: boolean;
  exported_at: number;
}

export function BackupSyncCard() {
  const [remoteInfo, setRemoteInfo] = useState<LanRemotePushInfo | null>(null);
  const [passphrase, setPassphrase] = useState("");
  const [davUrl, setDavUrl] = useState("");
  const [davUser, setDavUser] = useState("");
  const [davPass, setDavPass] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [status, setStatus] = useState<{ kind: "ok" | "err"; text: string } | null>(null);

  const toggleRemotePush = async () => {
    setStatus(null);
    if (remoteInfo) {
      await invoke("stop_lan_remote_push");
      setRemoteInfo(null);
      return;
    }
    setBusy("remote");
    try {
      const res = await invoke<LanRemotePushInfo>("start_lan_remote_push", {});
      setRemoteInfo(res);
    } catch (err) {
      setStatus({ kind: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(null);
    }
  };

  const handleExport = async () => {
    if (passphrase.trim().length < 4) {
      setStatus({ kind: "err", text: "请先输入至少 4 位加密口令" });
      return;
    }
    const target = await save({
      defaultPath: `superdownloader-backup-${new Date().toISOString().slice(0, 10)}.sdbackup.json`,
      filters: [{ name: "SuperDownloader Backup", extensions: ["json"] }],
    });
    if (!target) return;
    setBusy("export");
    setStatus(null);
    try {
      await invoke("export_encrypted_backup", { path: target, passphrase });
      setStatus({ kind: "ok", text: "已导出 AES-256-GCM 加密备份文件" });
    } catch (err) {
      setStatus({ kind: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(null);
    }
  };

  const handleImport = async () => {
    if (passphrase.trim().length < 4) {
      setStatus({ kind: "err", text: "请先输入备份解密口令" });
      return;
    }
    const picked = await open({
      multiple: false,
      filters: [{ name: "SuperDownloader Backup", extensions: ["json"] }],
    });
    if (!picked || Array.isArray(picked)) return;
    setBusy("import");
    setStatus(null);
    try {
      const summary = await invoke<BackupRestoreSummary>("import_encrypted_backup", {
        path: picked,
        passphrase,
      });
      setStatus({
        kind: "ok",
        text: `恢复成功：已导入配置、${summary.subscriptions_restored} 条订阅与历史记录（重启或刷新生效）`,
      });
    } catch (err) {
      setStatus({ kind: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(null);
    }
  };

  const handleWebDav = async (mode: "push" | "pull") => {
    if (!davUrl.trim() || passphrase.trim().length < 4) {
      setStatus({ kind: "err", text: "请填写 WebDAV 地址与至少 4 位加密口令" });
      return;
    }
    setBusy(mode);
    setStatus(null);
    try {
      const dav = {
        url: davUrl.trim(),
        username: davUser.trim(),
        password: davPass,
        passphrase,
      };
      if (mode === "push") {
        await invoke("webdav_push_backup", { dav });
        setStatus({ kind: "ok", text: "已加密上传备份至 WebDAV" });
      } else {
        const summary = await invoke<BackupRestoreSummary>("webdav_pull_backup", { dav });
        setStatus({
          kind: "ok",
          text: `WebDAV 拉取恢复成功（${summary.subscriptions_restored} 条订阅）`,
        });
      }
    } catch (err) {
      setStatus({ kind: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="divide-y">
      {/* LAN Remote Push Receiver */}
      <div className="space-y-3 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="flex items-center gap-1.5 text-sm font-medium text-foreground">
              <Radio size={15} className="text-primary" />
              手机远程推送下载到桌面
            </div>
            <p className="mt-0.5 text-xs text-muted-foreground">
              开启后手机端扫码配对，即可将 4K 视频、播放列表或磁力链接一键推给桌面端后台下载。
            </p>
          </div>
          <button
            type="button"
            disabled={busy === "remote"}
            onClick={() => void toggleRemotePush()}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-background px-3 text-xs font-medium text-foreground hover:bg-accent"
          >
            {busy === "remote" ? (
              <Loader2 size={13} className="animate-spin" />
            ) : remoteInfo ? (
              <StopCircle size={13} className="text-destructive" />
            ) : (
              <Radio size={13} className="text-primary" />
            )}
            {remoteInfo ? "停止接收服务" : "开启局域网接收"}
          </button>
        </div>

        {remoteInfo && (
          <div className="flex flex-col items-center gap-3 rounded-xl border bg-muted/20 p-3 sm:flex-row">
            <div
              className="shrink-0 overflow-hidden rounded-xl border bg-white p-2"
              dangerouslySetInnerHTML={{ __html: remoteInfo.qr_svg }}
            />
            <div className="min-w-0 space-y-1 text-xs text-muted-foreground">
              <p className="font-medium text-foreground">
                监听地址：{remoteInfo.host}:{remoteInfo.port}
              </p>
              <p className="break-all font-mono text-[11px]">{remoteInfo.pair_uri}</p>
              <p>请在 SuperDownloader 手机端扫码配对即可远程推送任务。</p>
            </div>
          </div>
        )}
      </div>

      {/* Encrypted Backup & WebDAV */}
      <div className="space-y-3 p-4">
        <div>
          <div className="text-sm font-medium text-foreground">加密备份与 WebDAV 同步</div>
          <p className="mt-0.5 text-xs text-muted-foreground">
            使用 PBKDF2 + AES-256-GCM 加密打包配置、订阅列表与历史记录，支持本地导入导出与坚果云 / Nextcloud / NAS WebDAV 同步。
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <input
            type="password"
            value={passphrase}
            onChange={(e) => setPassphrase(e.target.value)}
            placeholder="备份加解密口令（至少 4 位）"
            className="h-8 min-w-[200px] flex-1 rounded-lg border border-input bg-background px-2.5 text-xs outline-none focus:border-primary"
          />
          <button
            type="button"
            disabled={Boolean(busy)}
            onClick={() => void handleExport()}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-background px-2.5 text-xs font-medium hover:bg-accent disabled:opacity-40"
          >
            <Upload size={13} />
            导出加密备份
          </button>
          <button
            type="button"
            disabled={Boolean(busy)}
            onClick={() => void handleImport()}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-background px-2.5 text-xs font-medium hover:bg-accent disabled:opacity-40"
          >
            <Download size={13} />
            导入恢复
          </button>
        </div>

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
          <input
            type="text"
            value={davUrl}
            onChange={(e) => setDavUrl(e.target.value)}
            placeholder="WebDAV 目录地址 (https://...)"
            className="h-8 rounded-lg border border-input bg-background px-2.5 text-xs outline-none focus:border-primary"
          />
          <input
            type="text"
            value={davUser}
            onChange={(e) => setDavUser(e.target.value)}
            placeholder="WebDAV 用户名"
            className="h-8 rounded-lg border border-input bg-background px-2.5 text-xs outline-none focus:border-primary"
          />
          <input
            type="password"
            value={davPass}
            onChange={(e) => setDavPass(e.target.value)}
            placeholder="WebDAV 应用密码"
            className="h-8 rounded-lg border border-input bg-background px-2.5 text-xs outline-none focus:border-primary"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={Boolean(busy)}
            onClick={() => void handleWebDav("push")}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-primary px-3 text-xs font-medium text-primary-foreground hover:bg-primary/90 disabled:opacity-40"
          >
            {busy === "push" ? <Loader2 size={13} className="animate-spin" /> : <CloudUpload size={13} />}
            上传至 WebDAV
          </button>
          <button
            type="button"
            disabled={Boolean(busy)}
            onClick={() => void handleWebDav("pull")}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-background px-3 text-xs font-medium hover:bg-accent disabled:opacity-40"
          >
            {busy === "pull" ? <Loader2 size={13} className="animate-spin" /> : <CloudDownload size={13} />}
            从 WebDAV 恢复
          </button>
        </div>

        {status && (
          <p
            className={`text-xs ${
              status.kind === "ok"
                ? "text-emerald-600 dark:text-emerald-400"
                : "text-destructive"
            }`}
          >
            {status.text}
          </p>
        )}
      </div>
    </div>
  );
}
