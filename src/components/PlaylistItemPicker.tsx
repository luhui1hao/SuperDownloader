import { useMemo, useState } from "react";
import {
  Check,
  Film,
  Image as ImageIcon,
  Loader2,
  RotateCcw,
  Search,
  X,
} from "lucide-react";
import type { PlaylistItemPreview } from "@/stores/downloadStore";
import { formatMediaDuration } from "@/lib/mediaOptions";
import { cn } from "@/lib/utils";

interface PlaylistItemPickerProps {
  mode: "image" | "playlist";
  items: PlaylistItemPreview[];
  loading: boolean;
  error: string | null;
  selectedIndices: number[];
  currentIndex?: number | null;
  onToggleIndex: (index: number) => void;
  onSelectAll: () => void;
  onInvertSelection: () => void;
  onClearSelection: () => void;
  onRetry: () => void;
}

export function PlaylistItemPicker({
  mode,
  items,
  loading,
  error,
  selectedIndices,
  currentIndex,
  onToggleIndex,
  onSelectAll,
  onInvertSelection,
  onClearSelection,
  onRetry,
}: PlaylistItemPickerProps) {
  const [query, setQuery] = useState("");
  const selectedSet = useMemo(() => new Set(selectedIndices), [selectedIndices]);
  const isImageGrid = mode === "image";

  const filteredItems = useMemo(() => {
    const trimmed = query.trim().toLowerCase();
    if (!trimmed) return items;
    return items.filter(
      (item) =>
        item.title.toLowerCase().includes(trimmed) ||
        String(item.index).includes(trimmed)
    );
  }, [items, query]);

  if (loading) {
    return (
      <div className="mt-3 flex items-center justify-center gap-2 rounded-xl border border-dashed bg-secondary/40 px-4 py-8 text-xs text-muted-foreground">
        <Loader2 size={15} className="animate-spin text-primary" />
        <span>{isImageGrid ? "正在加载图片预览..." : "正在加载列表条目..."}</span>
      </div>
    );
  }

  if (error) {
    return (
      <div className="mt-3 flex flex-col items-center justify-center gap-2 rounded-xl border border-destructive/30 bg-destructive/5 px-4 py-6 text-center">
        <p className="text-xs text-destructive">{error}</p>
        <button
          type="button"
          onClick={onRetry}
          className="inline-flex h-7 items-center gap-1.5 rounded-lg border bg-card px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-secondary"
        >
          <RotateCcw size={12} />
          重新加载
        </button>
      </div>
    );
  }

  if (items.length === 0) {
    return (
      <div className="mt-3 rounded-xl border border-dashed bg-secondary/40 px-4 py-6 text-center text-xs text-muted-foreground">
        暂无可选择的条目
      </div>
    );
  }

  return (
    <div className="mt-3 rounded-xl border bg-background/60 p-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-xs font-medium text-foreground">
          已选{" "}
          <span className="text-primary tabular-nums">{selectedIndices.length}</span> /{" "}
          <span className="tabular-nums">{items.length}</span>{" "}
          {isImageGrid ? "张" : "项"}
        </p>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onSelectAll}
            disabled={selectedIndices.length === items.length}
            className="rounded-md px-2 py-1 text-xs text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-40"
          >
            全选
          </button>
          <button
            type="button"
            onClick={onInvertSelection}
            className="rounded-md px-2 py-1 text-xs text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
          >
            反选
          </button>
          <button
            type="button"
            onClick={onClearSelection}
            disabled={selectedIndices.length === 0}
            className="rounded-md px-2 py-1 text-xs text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-40"
          >
            清空
          </button>
        </div>
      </div>

      {!isImageGrid && items.length > 8 && (
        <div className="relative mt-2">
          <Search
            size={13}
            className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground"
          />
          <input
            type="search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="筛选标题或序号..."
            aria-label="筛选列表条目"
            className="h-8 w-full rounded-lg border bg-card pl-8 pr-7 text-xs outline-none transition-colors placeholder:text-muted-foreground/60 focus:border-primary focus:ring-2 focus:ring-primary/15"
          />
          {query && (
            <button
              type="button"
              onClick={() => setQuery("")}
              aria-label="清除筛选"
              className="absolute right-1.5 top-1/2 flex h-5 w-5 -translate-y-1/2 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground"
            >
              <X size={12} />
            </button>
          )}
        </div>
      )}

      {filteredItems.length === 0 ? (
        <p className="py-6 text-center text-xs text-muted-foreground">
          没有匹配的条目
        </p>
      ) : isImageGrid ? (
        <div className="mt-2.5 grid max-h-72 grid-cols-3 gap-2 overflow-y-auto pr-0.5 sm:grid-cols-4">
          {filteredItems.map((item) => {
            const selected = selectedSet.has(item.index);
            const isCurrent = currentIndex === item.index;
            return (
              <button
                key={item.index}
                type="button"
                role="checkbox"
                aria-checked={selected}
                onClick={() => onToggleIndex(item.index)}
                className={cn(
                  "group relative aspect-square overflow-hidden rounded-lg border text-left transition-all focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                  selected
                    ? "border-primary ring-2 ring-primary/25"
                    : "border-border/80 opacity-70 hover:opacity-100"
                )}
              >
                {item.thumbnail ? (
                  <img
                    src={item.thumbnail}
                    alt={`第 ${item.index} 张`}
                    referrerPolicy="no-referrer"
                    className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
                  />
                ) : (
                  <div className="flex h-full w-full flex-col items-center justify-center gap-1 bg-secondary/70 text-muted-foreground">
                    <ImageIcon size={20} strokeWidth={1.6} />
                    <span className="text-[11px] font-medium">#{item.index}</span>
                  </div>
                )}

                <span className="absolute left-1.5 top-1.5 rounded bg-black/60 px-1.5 py-0.5 text-[10px] font-medium text-white tabular-nums backdrop-blur-[2px]">
                  #{item.index}
                </span>

                <span
                  className={cn(
                    "absolute right-1.5 top-1.5 flex h-5 w-5 items-center justify-center rounded-full border transition-colors",
                    selected
                      ? "border-primary bg-primary text-primary-foreground shadow-sm"
                      : "border-white/80 bg-black/35 text-transparent"
                  )}
                >
                  <Check size={11} strokeWidth={2.75} />
                </span>

                <div className="pointer-events-none absolute inset-x-1.5 bottom-1.5 flex items-center justify-between gap-1">
                  {isCurrent && (
                    <span className="rounded bg-primary/90 px-1.5 py-0.5 text-[10px] font-medium text-primary-foreground">
                      当前
                    </span>
                  )}
                  {item.media_type === "Video" && (
                    <span className="ml-auto inline-flex items-center gap-0.5 rounded bg-black/65 px-1.5 py-0.5 text-[10px] font-medium text-white">
                      <Film size={10} />
                      视频
                    </span>
                  )}
                </div>
              </button>
            );
          })}
        </div>
      ) : (
        <div className="mt-2.5 max-h-64 space-y-1.5 overflow-y-auto pr-0.5">
          {filteredItems.map((item) => {
            const selected = selectedSet.has(item.index);
            const durationText = formatMediaDuration(item.duration);
            return (
              <button
                key={item.index}
                type="button"
                role="checkbox"
                aria-checked={selected}
                onClick={() => onToggleIndex(item.index)}
                className={cn(
                  "flex w-full items-center gap-2.5 rounded-lg border px-2.5 py-2 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                  selected
                    ? "border-primary/50 bg-primary/5"
                    : "border-transparent bg-card/80 hover:border-border hover:bg-card"
                )}
              >
                <span
                  className={cn(
                    "flex h-4 w-4 shrink-0 items-center justify-center rounded border transition-colors",
                    selected
                      ? "border-primary bg-primary text-primary-foreground"
                      : "border-muted-foreground/40 bg-background text-transparent"
                  )}
                >
                  <Check size={11} strokeWidth={2.75} />
                </span>

                <span className="w-6 shrink-0 text-right text-[11px] font-medium text-muted-foreground tabular-nums">
                  {String(item.index).padStart(2, "0")}
                </span>

                {item.thumbnail && (
                  <img
                    src={item.thumbnail}
                    alt=""
                    referrerPolicy="no-referrer"
                    className="h-9 w-16 shrink-0 rounded object-cover"
                  />
                )}

                <div className="min-w-0 flex-1">
                  <p className="truncate text-xs font-medium text-foreground">
                    {item.title}
                  </p>
                  <div className="mt-0.5 flex items-center gap-2 text-[11px] text-muted-foreground">
                    {durationText && <span className="tabular-nums">{durationText}</span>}
                    {item.media_type === "Image" && (
                      <span className="rounded bg-secondary px-1 py-0.2 text-[10px]">
                        图片
                      </span>
                    )}
                  </div>
                </div>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
