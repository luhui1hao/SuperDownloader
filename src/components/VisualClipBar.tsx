import { formatMediaDuration, parseClipTimestampSeconds } from "@/lib/mediaOptions";

interface VisualClipBarProps {
  duration: number;
  clipStart: string;
  clipEnd: string;
  onChange: (start: string, end: string) => void;
}

function secondsToTimestamp(secs: number): string {
  const clamped = Math.max(0, Math.floor(secs));
  const h = Math.floor(clamped / 3600);
  const m = Math.floor((clamped % 3600) / 60);
  const s = clamped % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function VisualClipBar({
  duration,
  clipStart,
  clipEnd,
  onChange,
}: VisualClipBarProps) {
  if (!Number.isFinite(duration) || duration <= 1) return null;
  const maxSecs = Math.floor(duration);
  const parsedStart = parseClipTimestampSeconds(clipStart) ?? 0;
  const parsedEnd = parseClipTimestampSeconds(clipEnd) ?? maxSecs;
  const startVal = Math.min(Math.max(0, Math.floor(parsedStart)), maxSecs - 1);
  const endVal = Math.min(Math.max(startVal + 1, Math.floor(parsedEnd)), maxSecs);

  const leftPct = (startVal / maxSecs) * 100;
  const widthPct = Math.max(1, ((endVal - startVal) / maxSecs) * 100);

  return (
    <div className="mt-2 rounded-xl border bg-background/70 p-2.5">
      <div className="mb-1.5 flex items-center justify-between text-[11px] text-muted-foreground">
        <span>可视化时间轴选段</span>
        <span>
          {secondsToTimestamp(startVal)} → {secondsToTimestamp(endVal)} /{" "}
          {formatMediaDuration(maxSecs)}
        </span>
      </div>
      <div className="relative h-2 w-full rounded-full bg-secondary">
        <div
          className="absolute top-0 h-2 rounded-full bg-primary/70"
          style={{ left: `${leftPct}%`, width: `${widthPct}%` }}
        />
      </div>
      <div className="mt-2 grid grid-cols-2 gap-2">
        <label className="flex flex-col gap-1 text-[10px] text-muted-foreground">
          <span>起点 ({secondsToTimestamp(startVal)})</span>
          <input
            type="range"
            min={0}
            max={maxSecs - 1}
            value={startVal}
            onChange={(e) => {
              const nextStart = Number(e.target.value);
              const nextEnd = Math.max(nextStart + 1, endVal);
              onChange(
                nextStart === 0 ? "" : secondsToTimestamp(nextStart),
                nextEnd >= maxSecs ? "" : secondsToTimestamp(nextEnd)
              );
            }}
            className="h-1.5 w-full accent-primary"
          />
        </label>
        <label className="flex flex-col gap-1 text-[10px] text-muted-foreground">
          <span>终点 ({secondsToTimestamp(endVal)})</span>
          <input
            type="range"
            min={1}
            max={maxSecs}
            value={endVal}
            onChange={(e) => {
              const nextEnd = Number(e.target.value);
              const nextStart = Math.min(startVal, nextEnd - 1);
              onChange(
                nextStart === 0 ? "" : secondsToTimestamp(nextStart),
                nextEnd >= maxSecs ? "" : secondsToTimestamp(nextEnd)
              );
            }}
            className="h-1.5 w-full accent-primary"
          />
        </label>
      </div>
    </div>
  );
}
