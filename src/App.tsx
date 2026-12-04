import { useEffect, useState } from "react";
import { Settings as SettingsIcon, Download, Clock, FileDown } from "lucide-react";
import { UrlInput } from "@/components/UrlInput";
import { FormatPicker } from "@/components/FormatPicker";
import { TaskList } from "@/components/TaskList";
import { History } from "@/components/History";
import { Settings } from "@/components/Settings";
import { FileDownload } from "@/components/FileDownload";
import { useConfirmation } from "@/components/ConfirmationDialog";
import { useDownloader } from "@/hooks/useDownloader";
import { cn } from "@/lib/utils";

type Tab = "downloads" | "files" | "history";

function App() {
  const [showSettings, setShowSettings] = useState(false);
  const [settingsDirty, setSettingsDirty] = useState(false);
  const [activeTab, setActiveTab] = useState<Tab>("downloads");
  const { videoInfo, browserHandoffSeq } = useDownloader();
  const { confirmAction, confirmationDialog } = useConfirmation();

  useEffect(() => {
    if (browserHandoffSeq > 0) {
      setShowSettings(false);
      setActiveTab("downloads");
    }
  }, [browserHandoffSeq]);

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
            下载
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
            文件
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
            历史
          </button>
        </nav>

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
            支持 YouTube、Bilibili、Instagram、X、TikTok 等 1800+ 网站
          </p>
        </footer>
      )}

      {confirmationDialog}
    </div>
  );
}

export default App;
