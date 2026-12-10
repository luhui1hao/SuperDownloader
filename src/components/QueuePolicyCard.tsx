import { Clock, Power, RotateCcw } from "lucide-react";
import type { AppConfig } from "@/stores/downloadStore";

interface QueuePolicyCardProps {
  config: AppConfig;
  onPatch: (patch: Partial<AppConfig>) => void;
}

export function QueuePolicyCard({ config, onPatch }: QueuePolicyCardProps) {
  return (
    <div className="divide-y">
      <div className="flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5 text-sm font-medium text-foreground">
            <RotateCcw size={14} className="text-primary" />
            失败自动重试（指数退避）
          </div>
          <p className="mt-0.5 text-xs text-muted-foreground">
            网络抖动导致下载失败时自动重试，0 表示不自动重试。
          </p>
        </div>
        <select
          value={config.max_auto_retries ?? 0}
          onChange={(e) => onPatch({ max_auto_retries: Number(e.target.value) })}
          className="h-8 rounded-lg border border-input bg-background px-2.5 text-xs outline-none focus:border-primary"
        >
          <option value={0}>关闭 (0 次)</option>
          <option value={1}>1 次</option>
          <option value={2}>2 次</option>
          <option value={3}>3 次</option>
          <option value={5}>5 次</option>
        </select>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5 text-sm font-medium text-foreground">
            <Power size={14} className="text-primary" />
            队列全部完成后执行动作
          </div>
          <p className="mt-0.5 text-xs text-muted-foreground">
            适合大批量或夜间下载任务，全部任务结束后自动休眠或关机。
          </p>
        </div>
        <select
          value={config.post_queue_action ?? ""}
          onChange={(e) =>
            onPatch({
              post_queue_action: e.target.value as "" | "none" | "sleep" | "shutdown",
            })
          }
          className="h-8 rounded-lg border border-input bg-background px-2.5 text-xs outline-none focus:border-primary"
        >
          <option value="">无动作</option>
          <option value="sleep">系统休眠</option>
          <option value="shutdown">系统关机</option>
        </select>
      </div>

      <div className="space-y-2.5 p-4">
        <div className="flex items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-1.5 text-sm font-medium text-foreground">
              <Clock size={14} className="text-primary" />
              定时下载窗口（夜间低峰）
            </div>
            <p className="mt-0.5 text-xs text-muted-foreground">
              开启后仅在指定时段自动调度新任务，避免白天占用带宽。
            </p>
          </div>
          <label className="inline-flex cursor-pointer items-center gap-2 text-xs">
            <input
              type="checkbox"
              checked={Boolean(config.schedule_enabled)}
              onChange={(e) => onPatch({ schedule_enabled: e.target.checked })}
              className="rounded border-input accent-primary"
            />
            <span>启用</span>
          </label>
        </div>
        {config.schedule_enabled && (
          <div className="flex items-center gap-2 text-xs text-muted-foreground">
            <span>允许时段：</span>
            <input
              type="number"
              min={0}
              max={23}
              value={config.schedule_start_hour ?? 0}
              onChange={(e) =>
                onPatch({
                  schedule_start_hour: Math.min(23, Math.max(0, Number(e.target.value) || 0)),
                })
              }
              className="h-7 w-16 rounded-md border border-input bg-background px-2 text-center text-foreground"
            />
            <span>:00 至</span>
            <input
              type="number"
              min={0}
              max={23}
              value={config.schedule_end_hour ?? 7}
              onChange={(e) =>
                onPatch({
                  schedule_end_hour: Math.min(23, Math.max(0, Number(e.target.value) || 0)),
                })
              }
              className="h-7 w-16 rounded-md border border-input bg-background px-2 text-center text-foreground"
            />
            <span>:00</span>
          </div>
        )}
      </div>
    </div>
  );
}
