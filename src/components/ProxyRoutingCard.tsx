import { useState } from "react";
import { Globe, Plus, Sparkles, Trash2 } from "lucide-react";
import {
  useDownloadStore,
  type ProxyAction,
  type ProxyRule,
} from "@/stores/downloadStore";

interface ProxyRoutingCardProps {
  rules: ProxyRule[];
  onChange: (rules: ProxyRule[]) => void;
}

export function ProxyRoutingCard({ rules, onChange }: ProxyRoutingCardProps) {
  const { getBuiltinCnDirectRules } = useDownloadStore();
  const [pattern, setPattern] = useState("");
  const [action, setAction] = useState<ProxyAction>("direct");
  const [customProxy, setCustomProxy] = useState("");

  const addRule = () => {
    const cleaned = pattern.trim();
    if (!cleaned) return;
    if (rules.some((r) => r.pattern.toLowerCase() === cleaned.toLowerCase())) {
      setPattern("");
      return;
    }
    onChange([
      ...rules,
      {
        pattern: cleaned,
        action,
        custom_proxy: action === "custom" ? customProxy.trim() : "",
        enabled: true,
      },
    ]);
    setPattern("");
    setCustomProxy("");
  };

  const applyCnPreset = async () => {
    try {
      const preset = await getBuiltinCnDirectRules();
      const existing = new Set(rules.map((r) => r.pattern.toLowerCase()));
      const merged = [
        ...rules,
        ...preset.filter((r) => !existing.has(r.pattern.toLowerCase())),
      ];
      onChange(merged);
    } catch (err) {
      console.error("Failed to load CN direct preset:", err);
    }
  };

  return (
    <div className="space-y-3 p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <div className="flex items-center gap-1.5 text-sm font-medium text-foreground">
            <Globe size={15} className="text-primary" />
            按站点分流代理规则
          </div>
          <p className="mt-0.5 text-xs text-muted-foreground">
            按域名精确控制直连、走全局代理或走独立代理，解决国内外站点混用代理的降速与风控问题。
          </p>
        </div>
        <button
          type="button"
          onClick={() => void applyCnPreset()}
          className="inline-flex h-7 items-center gap-1 rounded-lg border bg-background px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-accent"
        >
          <Sparkles size={12} className="text-primary" />
          一键导入国内站点直连
        </button>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <input
          type="text"
          value={pattern}
          onChange={(e) => setPattern(e.target.value)}
          placeholder="域名或通配符，如 bilibili.com / *.youtube.com"
          className="h-8 min-w-[200px] flex-1 rounded-lg border border-input bg-background px-2.5 text-xs outline-none focus:border-primary"
        />
        <select
          value={action}
          onChange={(e) => setAction(e.target.value as ProxyAction)}
          className="h-8 rounded-lg border border-input bg-background px-2 text-xs outline-none focus:border-primary"
        >
          <option value="direct">直连（不走代理）</option>
          <option value="global">走全局代理</option>
          <option value="custom">自定义代理</option>
        </select>
        {action === "custom" && (
          <input
            type="text"
            value={customProxy}
            onChange={(e) => setCustomProxy(e.target.value)}
            placeholder="socks5://127.0.0.1:10808"
            className="h-8 w-44 rounded-lg border border-input bg-background px-2.5 text-xs outline-none focus:border-primary"
          />
        )}
        <button
          type="button"
          onClick={addRule}
          disabled={!pattern.trim()}
          className="inline-flex h-8 items-center gap-1 rounded-lg bg-primary px-3 text-xs font-medium text-primary-foreground hover:bg-primary/90 disabled:opacity-40"
        >
          <Plus size={13} />
          添加规则
        </button>
      </div>

      {rules.length > 0 && (
        <div className="max-h-48 space-y-1.5 overflow-y-auto rounded-xl border bg-muted/20 p-2">
          {rules.map((rule, idx) => (
            <div
              key={`${rule.pattern}-${idx}`}
              className="flex items-center justify-between gap-2 rounded-lg border bg-card px-2.5 py-1.5 text-xs"
            >
              <label className="flex min-w-0 flex-1 items-center gap-2">
                <input
                  type="checkbox"
                  checked={rule.enabled}
                  onChange={(e) => {
                    const next = [...rules];
                    next[idx] = { ...rule, enabled: e.target.checked };
                    onChange(next);
                  }}
                  className="rounded border-input accent-primary"
                />
                <span className="truncate font-mono text-[11px] text-foreground">
                  {rule.pattern}
                </span>
              </label>
              <span className="shrink-0 rounded bg-secondary px-1.5 py-0.5 text-[10px] text-muted-foreground">
                {rule.action === "direct"
                  ? "直连"
                  : rule.action === "global"
                    ? "全局代理"
                    : rule.custom_proxy || "自定义代理"}
              </span>
              <button
                type="button"
                onClick={() => onChange(rules.filter((_, i) => i !== idx))}
                className="rounded p-1 text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
                aria-label="删除规则"
              >
                <Trash2 size={12} />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
