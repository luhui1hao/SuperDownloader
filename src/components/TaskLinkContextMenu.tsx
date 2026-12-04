import {
  AlertCircle,
  Check,
  Copy,
  Loader2,
} from "lucide-react";
import {
  useEffect,
  useRef,
  useState,
  type MouseEventHandler,
} from "react";
import { createPortal } from "react-dom";
import { writeClipboardText } from "@/lib/clipboard";

type CopyStatus = "idle" | "copying" | "copied" | "error";

const MENU_WIDTH = 152;
const MENU_HEIGHT = 44;
const VIEWPORT_GAP = 8;

export function useTaskLinkContextMenu(url: string) {
  const [position, setPosition] = useState<{ left: number; top: number } | null>(null);
  const [status, setStatus] = useState<CopyStatus>("idle");
  const closeTimer = useRef<number | null>(null);

  const close = () => {
    if (closeTimer.current !== null) {
      window.clearTimeout(closeTimer.current);
      closeTimer.current = null;
    }
    setPosition(null);
  };

  useEffect(() => {
    if (!position) return;

    const closeOnPointerDown = () => close();
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };

    document.addEventListener("pointerdown", closeOnPointerDown);
    window.addEventListener("keydown", closeOnEscape);
    window.addEventListener("resize", close);
    window.addEventListener("scroll", close, true);
    return () => {
      document.removeEventListener("pointerdown", closeOnPointerDown);
      window.removeEventListener("keydown", closeOnEscape);
      window.removeEventListener("resize", close);
      window.removeEventListener("scroll", close, true);
    };
  }, [position]);

  useEffect(
    () => () => {
      if (closeTimer.current !== null) window.clearTimeout(closeTimer.current);
    },
    []
  );

  const onContextMenu: MouseEventHandler<HTMLElement> = (event) => {
    event.preventDefault();
    const bounds = event.currentTarget.getBoundingClientRect();
    const requestedLeft = event.clientX || bounds.left + 24;
    const requestedTop = event.clientY || bounds.top + 24;

    setStatus("idle");
    setPosition({
      left: Math.max(
        VIEWPORT_GAP,
        Math.min(requestedLeft, window.innerWidth - MENU_WIDTH - VIEWPORT_GAP)
      ),
      top: Math.max(
        VIEWPORT_GAP,
        Math.min(requestedTop, window.innerHeight - MENU_HEIGHT - VIEWPORT_GAP)
      ),
    });
  };

  const copyLink = async () => {
    if (status === "copying") return;
    setStatus("copying");
    try {
      await writeClipboardText(url);
      setStatus("copied");
      closeTimer.current = window.setTimeout(close, 650);
    } catch {
      setStatus("error");
    }
  };

  const icon = {
    idle: <Copy size={15} />,
    copying: <Loader2 size={15} className="animate-spin" />,
    copied: <Check size={15} className="text-success" />,
    error: <AlertCircle size={15} className="text-destructive" />,
  }[status];
  const label = {
    idle: "复制链接",
    copying: "正在复制...",
    copied: "已复制",
    error: "复制失败",
  }[status];

  const contextMenu = position
    ? createPortal(
        <div
          role="menu"
          aria-label="任务操作"
          onContextMenu={(event) => event.preventDefault()}
          onPointerDown={(event) => event.stopPropagation()}
          className="fixed z-[100] w-38 rounded-xl border bg-popover p-1 shadow-[0_8px_24px_rgba(31,29,26,0.12)]"
          style={{ left: position.left, top: position.top }}
        >
          <button
            type="button"
            role="menuitem"
            autoFocus
            disabled={status === "copying"}
            onClick={() => void copyLink()}
            className="flex h-9 w-full items-center gap-2 rounded-lg px-2.5 text-left text-sm hover:bg-secondary focus:bg-secondary focus:outline-none disabled:cursor-wait"
          >
            {icon}
            <span>{label}</span>
          </button>
        </div>,
        document.body
      )
    : null;

  return { onContextMenu, contextMenu };
}
