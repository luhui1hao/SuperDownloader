import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  Settings as SettingsIcon,
  Download,
  Clock,
  FileDown,
  Languages,
  Monitor,
  Moon,
  Rss,
  Sun,
  Upload,
} from "lucide-react";
import { UrlInput } from "@/components/UrlInput";
import { FormatPicker } from "@/components/FormatPicker";
import { TaskList } from "@/components/TaskList";
import { History } from "@/components/History";
import { Settings } from "@/components/Settings";
import { FileDownload } from "@/components/FileDownload";
import { Subscriptions } from "@/components/Subscriptions";
import { BatchImportDialog } from "@/components/BatchImportDialog";
import { ClipboardToast } from "@/components/ClipboardToast";
import { useConfirmation } from "@/components/ConfirmationDialog";
import { useDownloader } from "@/hooks/useDownloader";
import { useT } from "@/lib/i18n";
import {
  nextThemeMode,
  normalizeThemeMode,
  subscribeSystemTheme,
  themeLabel,
} from "@/lib/theme";
import { useDownloadStore } from "@/stores/downloadStore";
import { cn } from "@/lib/utils";

type Tab = "downloads" | "files" | "subscriptions" | "history";

function App() {
  const { locale, t } = useT();
  const [showSettings, setShowSettings] = useState(false);
  const [settingsDirty, setSettingsDirty] = useState(false);
  const [activeTab, setActiveTab] = useState<Tab>("downloads");
  const [isDraggingFiles, setIsDraggingFiles] = useState(false);
  const [dropNotice, setDropNotice] = useState<string | null>(null);
  const { videoInfo, browserHandoffSeq } = useDownloader();
  const {
    config,
    setThemeMode,
    setLanguageMode,
    openBatchImport,
    readTextFileUrls,
    startTorrentFileDownload,
  } = useDownloadStore();
  const { confirmAction, confirmationDialog } = useConfirmation();
  const themeMode = normalizeThemeMode(config?.theme);

  useEffect(() => subscribeSystemTheme(themeMode), [themeMode]);

  useEffect(() => {
    if (browserHandoffSeq > 0) {
      setShowSettings(false);
      setActiveTab("downloads");
    }
  }, [browserHandoffSeq]);

  useEffect(() => {
    if (!dropNotice) return;
    const timer = window.setTimeout(() => setDropNotice(null), 4000);
    return () => window.clearTimeout(timer);
  }, [dropNotice]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let active = true;

    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!active) return;
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setIsDraggingFiles(true);
          return;
        }
        if (payload.type === "leave") {
          setIsDraggingFiles(false);
          return;
        }
        if (payload.type === "drop") {
          setIsDraggingFiles(false);
          const paths = payload.paths ?? [];
          if (paths.length === 0) return;

          const torrentPaths = paths.filter((path) =>
            path.toLowerCase().endsWith(".torrent")
          );
          const textPaths = paths.filter((path) =>
            path.toLowerCase().endsWith(".txt")
          );

          if (torrentPaths.length === 0 && textPaths.length === 0) {
            setDropNotice("请拖入 .torrent 种子文件或 .txt 链接清单文件");
            return;
          }

          void (async () => {
            try {
              if (torrentPaths.length > 0) {
                setShowSettings(false);
                setActiveTab("files");
                for (const path of torrentPaths) {
                  await startTorrentFileDownload(path);
                }
              }
              if (textPaths.length > 0) {
                const collected: string[] = [];
                for (const path of textPaths) {
                  const urls = await readTextFileUrls(path);
                  collected.push(...urls);
                }
                const unique = Array.from(new Set(collected));
                if (unique.length > 0) {
                  setShowSettings(false);
                  openBatchImport(unique, activeTab === "files" ? "file" : "media");
                }
              }
            } catch (caught) {
              setDropNotice(caught instanceof Error ? caught.message : String(caught));
            }
          })();
        }
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => undefined);

    return () => {
      active = false;
      unlisten?.();
    };
  }, [activeTab, openBatchImport, readTextFileUrls, startTorrentFileDownload]);

  const leaveSettingsThen = (action: () => void) => {
    if (!showSettings || !settingsDirty) {
      action();
      return;
    }
    confirmAction({
      title: "放弃未保存的更改？",
      description: "当前设置尚未保存，离开设置页后这些修改将会丢失。",
      confirmLabel: "放弃更改",
      onConfirm: () => {
        setSettingsDirty(false);
        action();
      },
    });
  };

  const handleSelectTab = (tab: Tab) => {
    leaveSettingsThen(() => {
      setShowSettings(false);
      setActiveTab(tab);
    });
  };

  const handleToggleSettings = () => {
    if (showSettings) {
      leaveSettingsThen(() => setShowSettings(false));
    } else {
      setShowSettings(true);
    }
  };

  return (
    <div className="flex h-screen flex-col bg-background">
      {/* Unified Titlebar / Header */}
      <header
        data-tauri-drag-region
        className="relative flex h-11 shrink-0 select-none items-center justify-end border-b border-border/80 bg-background/95 px-4 backdrop-blur-sm"
      >
        {/* Centered Tab navigation */}
        <nav className="absolute left-1/2 flex -translate-x-1/2 items-center rounded-[10px] bg-secondary p-[3px]">
          <button
            type="button"
            onClick={() => handleSelectTab("downloads")}
            className={cn(
              "flex h-7 items-center gap-1.5 rounded-[7px] px-3 text-xs font-medium transition-colors",
              !showSettings && activeTab === "downloads"
                ? "bg-card text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.08)]"
                : "text-muted-foreground hover:text-foreground"
            )}
          >
            <Download size={13} />
            {t("nav.downloads")}
          </button>
          <button
            type="button"
            onClick={() => handleSelectTab("files")}
            className={cn(
              "flex h-7 items-center gap-1.5 rounded-[7px] px-3 text-xs font-medium transition-colors",
              !showSettings && activeTab === "files"
                ? "bg-card text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.08)]"
                : "text-muted-foreground hover:text-foreground"
            )}
          >
            <FileDown size={13} />
            {t("nav.files")}
          </button>
          <button
            type="button"
            onClick={() => handleSelectTab("subscriptions")}
            className={cn(
              "flex h-7 items-center gap-1.5 rounded-[7px] px-3 text-xs font-medium transition-colors",
              !showSettings && activeTab === "subscriptions"
                ? "bg-card text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.08)]"
                : "text-muted-foreground hover:text-foreground"
            )}
          >
            <Rss size={13} />
            {t("nav.subscriptions")}
          </button>
          <button
            type="button"
            onClick={() => handleSelectTab("history")}
            className={cn(
              "flex h-7 items-center gap-1.5 rounded-[7px] px-3 text-xs font-medium transition-colors",
              !showSettings && activeTab === "history"
                ? "bg-card text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.08)]"
                : "text-muted-foreground hover:text-foreground"
            )}
          >
            <Clock size={13} />
            {t("nav.history")}
          </button>
        </nav>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() =>
              void setLanguageMode(locale === "zh-CN" ? "en-US" : "zh-CN")
            }
            aria-label={locale === "zh-CN" ? "Switch to English" : "切换为简体中文"}
            title={locale === "zh-CN" ? "Switch to English" : "切换为简体中文"}
            className="flex h-8 items-center gap-1 rounded-lg px-2 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          >
            <Languages size={14} />
            <span>{locale === "zh-CN" ? "EN" : "中"}</span>
          </button>

          <button
            type="button"
            onClick={() => void setThemeMode(nextThemeMode(themeMode))}
            aria-label={`切换主题（当前：${themeLabel(themeMode)}）`}
            title={`主题：${themeLabel(themeMode)}（点击切换）`}
            className="flex h-8 w-8 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          >
            {themeMode === "dark" ? (
              <Moon size={15} />
            ) : themeMode === "light" ? (
              <Sun size={15} />
            ) : (
              <Monitor size={15} />
            )}
          </button>

          <button
            type="button"
            onClick={handleToggleSettings}
            aria-pressed={showSettings}
            aria-label="设置"
            className={cn(
              "relative flex h-8 w-8 items-center justify-center rounded-lg transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
              showSettings
                ? "bg-primary/12 text-primary"
                : "text-muted-foreground hover:bg-secondary hover:text-foreground"
            )}
            title="设置"
          >
            <SettingsIcon size={16} />
            {showSettings && settingsDirty && (
              <span
                aria-hidden="true"
                className="absolute right-1.5 top-1.5 h-1.5 w-1.5 rounded-full bg-primary"
              />
            )}
          </button>
        </div>
      </header>

      {/* Main content (kept mounted when Settings is open to preserve draft input) */}
      <main
        className={cn(
          "flex min-h-0 flex-1 flex-col overflow-hidden",
          showSettings && "hidden"
        )}
      >
        {activeTab === "downloads" ? (
          <>
            {/* Pinned URL Input */}
            <div className="shrink-0 border-b border-border/60 bg-background px-6 py-4">
              <div className="mx-auto max-w-2xl">
                <UrlInput />
              </div>
            </div>

            {/* Scrollable Format Picker & Task List */}
            <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">
              <div className="mx-auto max-w-2xl space-y-5">
                {videoInfo && <FormatPicker />}
                <TaskList />
              </div>
            </div>
          </>
        ) : activeTab === "files" ? (
          <FileDownload />
        ) : activeTab === "subscriptions" ? (
          <div className="min-h-0 flex-1 overflow-y-auto px-6 py-6">
            <div className="mx-auto max-w-2xl">
              <Subscriptions />
            </div>
          </div>
        ) : (
          <div className="min-h-0 flex-1 overflow-y-auto px-6 py-6">
            <div className="mx-auto max-w-2xl">
              <History />
            </div>
          </div>
        )}
      </main>

      {/* Settings Workspace */}
      {showSettings && (
        <Settings
          onClose={() => {
            setSettingsDirty(false);
            setShowSettings(false);
          }}
          onDirtyChange={setSettingsDirty}
        />
      )}

      {/* Footer status bar */}
      {!showSettings && (
        <footer className="shrink-0 border-t px-6 py-2">
          <p className="text-center text-xs text-muted-foreground">
            {t("footer.supported")}
          </p>
        </footer>
      )}

      {confirmationDialog}

      <BatchImportDialog
        onSwitchTab={(tab) => {
          setShowSettings(false);
          setActiveTab(tab);
        }}
      />

      <ClipboardToast
        onSelectTab={(tab) => {
          setShowSettings(false);
          setActiveTab(tab);
        }}
      />

      {isDraggingFiles && (
        <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-background/80 p-6 backdrop-blur-xs">
          <div className="flex flex-col items-center gap-3 rounded-2xl border-2 border-dashed border-primary bg-card px-10 py-8 text-center shadow-lg">
            <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-primary/10 text-primary">
              <Upload size={24} />
            </div>
            <p className="text-sm font-semibold text-foreground">
              {t("drop.title")}
            </p>
            <p className="text-xs text-muted-foreground">
              {t("drop.subtitle")}
            </p>
          </div>
        </div>
      )}

      {dropNotice && (
        <div
          role="status"
          className="fixed bottom-12 left-1/2 z-40 -translate-x-1/2 rounded-xl border bg-card px-4 py-2 text-xs font-medium text-foreground shadow-md"
        >
          {dropNotice}
        </div>
      )}
    </div>
  );
}

export default App;
