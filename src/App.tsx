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
      {/* Header */}
      <header className="flex shrink-0 items-center justify-between border-b px-6 py-3">
        <div className="flex items-center gap-2">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-primary text-primary-foreground">
            <Download size={18} />
          </div>
          <div>
            <h1 className="text-sm font-bold leading-tight">SuperDownloader</h1>
            <p className="text-xs text-muted-foreground">万能下载器</p>
          </div>
        </div>
        <div className="flex items-center gap-1">
          {/* Tab navigation */}
          <nav className="mr-2 flex items-center rounded-lg bg-secondary p-0.5">
            <button
              type="button"
              onClick={() => handleSelectTab("downloads")}
              className={cn(
                "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors",
                !showSettings && activeTab === "downloads"
                  ? "bg-background text-foreground shadow-sm"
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
                "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors",
                !showSettings && activeTab === "files"
                  ? "bg-background text-foreground shadow-sm"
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
                "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors",
                !showSettings && activeTab === "history"
                  ? "bg-background text-foreground shadow-sm"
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
              "relative rounded-lg p-2 transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
              showSettings
                ? "bg-primary/10 text-primary"
                : "text-muted-foreground hover:bg-accent hover:text-foreground"
            )}
            title="设置"
          >
            <SettingsIcon size={18} />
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
          "flex-1 overflow-y-auto px-6 py-4",
          showSettings && "hidden"
        )}
      >
        <div
          className={cn(
            "mx-auto space-y-4",
            activeTab === "files" ? "max-w-4xl" : "max-w-2xl"
          )}
        >
          {activeTab === "downloads" ? (
            <>
              {/* URL Input */}
              <UrlInput />

              {/* Format Picker (shown after parsing) */}
              {videoInfo && <FormatPicker />}

              {/* Task List */}
              <TaskList />
            </>
          ) : activeTab === "files" ? (
            <FileDownload />
          ) : (
            <History />
          )}
        </div>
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
