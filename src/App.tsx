import { useState } from "react";
import { Settings as SettingsIcon, Download, Clock, FileDown } from "lucide-react";
import { UrlInput } from "@/components/UrlInput";
import { FormatPicker } from "@/components/FormatPicker";
import { TaskList } from "@/components/TaskList";
import { History } from "@/components/History";
import { Settings } from "@/components/Settings";
import { FileDownload } from "@/components/FileDownload";
import { useDownloader } from "@/hooks/useDownloader";
import { cn } from "@/lib/utils";

type Tab = "downloads" | "files" | "history";

function App() {
  const [showSettings, setShowSettings] = useState(false);
  const [activeTab, setActiveTab] = useState<Tab>("downloads");
  const { videoInfo } = useDownloader();

  return (
    <div className="flex h-screen flex-col bg-background">
      {/* Header */}
      <header className="flex items-center justify-between border-b px-6 py-3">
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
              onClick={() => setActiveTab("downloads")}
              className={cn(
                "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors",
                activeTab === "downloads"
                  ? "bg-background text-foreground shadow-sm"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              <Download size={13} />
              下载
            </button>
            <button
              onClick={() => setActiveTab("files")}
              className={cn(
                "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors",
                activeTab === "files"
                  ? "bg-background text-foreground shadow-sm"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              <FileDown size={13} />
              文件
            </button>
            <button
              onClick={() => setActiveTab("history")}
              className={cn(
                "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors",
                activeTab === "history"
                  ? "bg-background text-foreground shadow-sm"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              <Clock size={13} />
              历史
            </button>
          </nav>
          <button
            onClick={() => setShowSettings(true)}
            className="rounded-lg p-2 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
            title="设置"
          >
            <SettingsIcon size={18} />
          </button>
        </div>
      </header>

      {/* Main content */}
      <main className="flex-1 overflow-y-auto px-6 py-4">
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

      {/* Footer status bar */}
      <footer className="border-t px-6 py-2">
        <p className="text-center text-xs text-muted-foreground">
          支持 YouTube、Bilibili、Instagram、X、TikTok 等 1800+ 网站
        </p>
      </footer>

      {/* Settings Modal */}
      {showSettings && <Settings onClose={() => setShowSettings(false)} />}
    </div>
  );
}

export default App;
