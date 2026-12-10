import { Terminal, Webhook } from "lucide-react";
import type { AppConfig } from "@/stores/downloadStore";

interface LocalApiCardProps {
  config: AppConfig;
  onPatch: (patch: Partial<AppConfig>) => void;
}

export function LocalApiCard({ config, onPatch }: LocalApiCardProps) {
  return (
    <div className="divide-y">
      <div className="space-y-3 p-4">
        <div className="flex items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-1.5 text-sm font-medium text-foreground">
              <Terminal size={14} className="text-primary" />
              本地 HTTP API（CLI / Raycast / 自动化集成）
            </div>
            <p className="mt-0.5 text-xs text-muted-foreground">
              仅监听本机 127.0.0.1，支持 <code className="rounded bg-muted px-1">sd push</code>、Raycast 插件或 n8n 脚本直接推送任务。
            </p>
          </div>
          <label className="inline-flex cursor-pointer items-center gap-2 text-xs">
            <input
              type="checkbox"
              checked={Boolean(config.local_api_enabled)}
              onChange={(e) => onPatch({ local_api_enabled: e.target.checked })}
              className="rounded border-input accent-primary"
            />
            <span>启用</span>
          </label>
        </div>

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <label className="space-y-1 text-xs text-muted-foreground">
            <span>监听端口</span>
            <input
              type="number"
              min={1024}
              max={65535}
              value={config.local_api_port ?? 17890}
              onChange={(e) =>
                onPatch({ local_api_port: Math.max(1024, Number(e.target.value) || 17890) })
              }
              className="h-8 w-full rounded-lg border border-input bg-background px-2.5 text-xs text-foreground outline-none focus:border-primary"
            />
          </label>
          <label className="space-y-1 text-xs text-muted-foreground">
            <span>Bearer Token（可选鉴权）</span>
            <input
              type="password"
              value={config.local_api_token ?? ""}
              onChange={(e) => onPatch({ local_api_token: e.target.value })}
              placeholder="留空则本机免鉴权"
              className="h-8 w-full rounded-lg border border-input bg-background px-2.5 text-xs text-foreground outline-none focus:border-primary"
            />
          </label>
        </div>
      </div>

      <div className="space-y-2 p-4">
        <div className="flex items-center gap-1.5 text-sm font-medium text-foreground">
          <Webhook size={14} className="text-primary" />
          下载完成 Webhook 回调
        </div>
        <p className="text-xs text-muted-foreground">
          每次任务完成后向指定地址发送 JSON POST 事件（含标题、源链接与本地路径）。
        </p>
        <input
          type="text"
          value={config.webhook_url ?? ""}
          onChange={(e) => onPatch({ webhook_url: e.target.value })}
          placeholder="https://example.com/webhook/superdownloader"
          className="h-8 w-full rounded-lg border border-input bg-background px-2.5 text-xs text-foreground outline-none focus:border-primary"
        />
      </div>
    </div>
  );
}
