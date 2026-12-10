import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentType,
  type ReactNode,
} from "react";
import {
  AlertCircle,
  ArrowLeft,
  Check,
  CheckCircle2,
  Copy,
  FolderDown,
  FolderOpen,
  Gauge,
  Globe,
  Minus,
  Monitor,
  Plus,
  Puzzle,
  RefreshCw,
  RotateCcw,
  Save,
  Smartphone,
  X,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  BROWSER_OPTIONS,
  FILE_CONNECTION_PRESETS,
  FORMAT_OPTIONS,
  FRAGMENT_PRESETS,
  LANGUAGE_OPTIONS,
  MAX_CONCURRENT_DOWNLOADS,
  MAX_FILE_CONNECTIONS,
  MAX_VIDEO_FRAGMENTS,
  MIN_CONCURRENT_DOWNLOADS,
  MIN_FILE_CONNECTIONS,
  MIN_SPEED_LIMIT_KBPS,
  MIN_VIDEO_FRAGMENTS,
  MAX_SPEED_LIMIT_KBPS,
  ORGANIZE_MODE_OPTIONS,
  SPEED_LIMIT_PRESETS,
  TEMPLATE_VARIABLES,
  THEME_OPTIONS,
  TORRENT_ENGINE_OPTIONS,
  createSettingsDraft,
  formatEngineUpdateError,
  formatEngineUpdateSuccess,
  getDirtyCategories,
  getErrorCategories,
  getFirstErrorField,
  insertTemplateVariable,
  previewFilenameTemplate,
  validateSettingsDraft,
  type EngineUpdateStatus,
  type SettingsCategoryId,
  type SettingsDraft,
  type SettingsValidationErrors,
} from "@/lib/settings";
import { writeClipboardText } from "@/lib/clipboard";
import { cn } from "@/lib/utils";
import { useDownloadStore } from "@/stores/downloadStore";
import { useConfirmation } from "./ConfirmationDialog";
import { MobileCookieSyncCard } from "./MobileCookieSyncCard";
import { ProxyRoutingCard } from "./ProxyRoutingCard";
import { QueuePolicyCard } from "./QueuePolicyCard";
import { BackupSyncCard } from "./BackupSyncCard";
import { LocalApiCard } from "./LocalApiCard";

interface CategoryMeta {
  id: SettingsCategoryId;
  label: string;
  subtitle: string;
  icon: ComponentType<{ size?: number; className?: string }>;
}

const CATEGORIES: ReadonlyArray<CategoryMeta> = [
  {
    id: "appearance",
    label: "外观与桌面",
    subtitle: "设置深浅色主题、系统托盘常驻与下载完成通知",
    icon: Monitor,
  },
  {
    id: "storage",
    label: "下载与存储",
    subtitle: "管理默认保存位置、文件命名规则与视频画质偏好",
    icon: FolderDown,
  },
  {
    id: "performance",
    label: "速度与并行",
    subtitle: "控制任务队列并发上限与文件、视频的单任务并行加速",
    icon: Gauge,
  },
  {
    id: "network",
    label: "网络与登录",
    subtitle: "配置代理服务器、按站点分流规则与浏览器会话读取方式",
    icon: Globe,
  },
  {
    id: "sync",
    label: "跨端与自动化",
    subtitle: "手机端局域网协同、加密备份 / WebDAV 与本地 HTTP API",
    icon: Smartphone,
  },
  {
    id: "updates",
    label: "引擎与更新",
    subtitle: "管理 yt-dlp 下载引擎维护策略与应用版本更新",
    icon: RefreshCw,
  },
];

function SectionGroup({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="space-y-2.5">
      <h3 className="px-0.5 text-xs font-medium text-muted-foreground">{title}</h3>
      <div className="divide-y rounded-2xl border bg-card">{children}</div>
    </section>
  );
}

function ToggleSwitch({
  id,
  checked,
  onChange,
  ariaLabelledBy,
}: {
  id: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  ariaLabelledBy?: string;
}) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-labelledby={ariaLabelledBy}
      onClick={() => onChange(!checked)}
      className={cn(
        "relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border-2 border-transparent transition-colors duration-150",
        "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
        checked ? "bg-primary" : "bg-muted-foreground/30"
      )}
    >
      <span
        className={cn(
          "pointer-events-none block h-5 w-5 rounded-full bg-card shadow-xs transition-transform duration-150",
          checked ? "translate-x-5" : "translate-x-0"
        )}
      />
    </button>
  );
}

function NumericStepper({
  id,
  name,
  value,
  min,
  max,
  error,
  describedBy,
  inputRef,
  onChange,
}: {
  id: string;
  name: string;
  value: string;
  min: number;
  max: number;
  error?: string;
  describedBy: string;
  inputRef?: React.RefObject<HTMLInputElement | null>;
  onChange: (nextValue: string) => void;
}) {
  const numericValue = Number(value.trim());
  const isInteger = Number.isInteger(numericValue);
  const canDecrement = !isInteger || numericValue > min;
  const canIncrement = !isInteger || numericValue < max;

  const stepBy = (delta: number) => {
    const base = isInteger ? numericValue : delta > 0 ? min - 1 : max + 1;
    const clamped = Math.min(max, Math.max(min, base + delta));
    onChange(String(clamped));
  };

  return (
    <div
      className={cn(
        "inline-flex items-center overflow-hidden rounded-lg border bg-background transition-colors",
        error
          ? "border-destructive"
          : "focus-within:border-primary focus-within:ring-2 focus-within:ring-primary/20"
      )}
    >
      <button
        type="button"
        onClick={() => stepBy(-1)}
        disabled={!canDecrement}
        aria-label="减少"
        className="flex h-9 w-9 items-center justify-center text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:cursor-not-allowed disabled:opacity-35"
      >
        <Minus size={14} />
      </button>
      <input
        ref={inputRef}
        id={id}
        name={name}
        type="text"
        inputMode="numeric"
        autoComplete="off"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        aria-describedby={describedBy}
        aria-invalid={Boolean(error)}
        className="h-9 w-14 border-x bg-transparent text-center text-sm font-medium tabular-nums outline-none"
      />
      <button
        type="button"
        onClick={() => stepBy(1)}
        disabled={!canIncrement}
        aria-label="增加"
        className="flex h-9 w-9 items-center justify-center text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:cursor-not-allowed disabled:opacity-35"
      >
        <Plus size={14} />
      </button>
    </div>
  );
}

export function Settings({
  onClose,
  onDirtyChange,
}: {
  onClose: () => void;
  onDirtyChange?: (dirty: boolean) => void;
}) {
  const {
    appVersion,
    config,
    installAppUpdate,
    loadAppVersion,
    saveConfig,
    updateYtdlp,
  } = useDownloadStore();

  const [activeCategory, setActiveCategory] =
    useState<SettingsCategoryId>("appearance");
  const [draft, setDraft] = useState<SettingsDraft>(() =>
    createSettingsDraft(config)
  );
  const [hasUserEdited, setHasUserEdited] = useState(false);
  const [validationErrors, setValidationErrors] =
    useState<SettingsValidationErrors>({});
  const [isSaving, setIsSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [justSaved, setJustSaved] = useState(false);

  const [isUpdatingEngine, setIsUpdatingEngine] = useState(false);
  const [engineUpdateStatus, setEngineUpdateStatus] =
    useState<EngineUpdateStatus | null>(null);
  const [isAppUpdating, setIsAppUpdating] = useState(false);
  const [appUpdateStatus, setAppUpdateStatus] = useState<{
    kind: "info" | "success" | "error";
    text: string;
  } | null>(null);
  const [appUpdateNotes, setAppUpdateNotes] = useState<string | null>(null);

  const [pendingFocusField, setPendingFocusField] = useState<
    keyof SettingsValidationErrors | null
  >(null);
  const [connectingBrowser, setConnectingBrowser] = useState<"chrome" | "edge" | null>(null);
  const [bridgeExtensionDir, setBridgeExtensionDir] = useState<string | null>(null);
  const [bridgeDirCopied, setBridgeDirCopied] = useState(false);
  const [bridgeSetupMessage, setBridgeSetupMessage] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);
  const bridgeCopyTimerRef = useRef<number | null>(null);

  const downloadPathInputRef = useRef<HTMLInputElement>(null);
  const filenameTemplateInputRef = useRef<HTMLInputElement>(null);
  const maxConcurrentInputRef = useRef<HTMLInputElement>(null);
  const fileConcurrencyInputRef = useRef<HTMLInputElement>(null);
  const fragmentInputRef = useRef<HTMLInputElement>(null);
  const speedLimitInputRef = useRef<HTMLInputElement>(null);

  const { confirmAction, confirmationDialog } = useConfirmation();

  // Sync draft when config loads asynchronously after mount if user hasn't edited yet.
  useEffect(() => {
    if (config && !hasUserEdited) {
      setDraft(createSettingsDraft(config));
    }
  }, [config, hasUserEdited]);

  useEffect(() => {
    let mounted = true;
    void loadAppVersion().catch((error) => {
      if (mounted) {
        setAppUpdateStatus({
          kind: "error",
          text: `无法读取当前版本：${
            error instanceof Error ? error.message : String(error)
          }`,
        });
      }
    });
    return () => {
      mounted = false;
    };
  }, [loadAppVersion]);

  useEffect(() => {
    return () => {
      if (bridgeCopyTimerRef.current !== null) {
        window.clearTimeout(bridgeCopyTimerRef.current);
      }
    };
  }, []);

  const markBridgeDirCopied = () => {
    setBridgeDirCopied(true);
    if (bridgeCopyTimerRef.current !== null) {
      window.clearTimeout(bridgeCopyTimerRef.current);
    }
    bridgeCopyTimerRef.current = window.setTimeout(() => {
      setBridgeDirCopied(false);
      bridgeCopyTimerRef.current = null;
    }, 2000);
  };

  const handleCopyBridgeExtensionDir = async () => {
    if (!bridgeExtensionDir) return;
    try {
      await writeClipboardText(bridgeExtensionDir);
      markBridgeDirCopied();
    } catch (error) {
      setBridgeSetupMessage({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    }
  };

  const handleRevealBridgeExtensionDir = async () => {
    try {
      const dir = await invoke<string>("reveal_browser_extension_dir");
      setBridgeExtensionDir(dir);
    } catch (error) {
      setBridgeSetupMessage({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    }
  };

  const handleConnectBrowserExtension = async (browser: "chrome" | "edge") => {
    setConnectingBrowser(browser);
    setBridgeSetupMessage(null);
    try {
      const result = await invoke<{ extension_dir: string; browser: string }>(
        "setup_chrome_session_bridge",
        { browser }
      );
      setBridgeExtensionDir(result.extension_dir);
      let copied = false;
      try {
        await writeClipboardText(result.extension_dir);
        copied = true;
        markBridgeDirCopied();
      } catch {
        // Best-effort auto-copy; user can still drag folder or copy manually.
      }
      const label = result.browser === "edge" ? "Microsoft Edge" : "Google Chrome";
      setBridgeSetupMessage({
        kind: "success",
        text: `已为 ${label} 注册本机桥接组件、打开扩展管理页，并在文件管理器中选中了扩展文件夹${copied ? "（路径已自动复制）" : ""}。开启“开发者模式”后，直接将高亮的 browser-extension 文件夹拖入扩展页即可（或点击“加载已解压的扩展程序”粘贴下方路径）。`,
      });
    } catch (error) {
      setBridgeSetupMessage({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setConnectingBrowser(null);
    }
  };

  const dirtyCategories = useMemo(
    () => getDirtyCategories(draft, config),
    [draft, config]
  );
  const isDirty = dirtyCategories.size > 0;
  const errorCategories = useMemo(
    () => getErrorCategories(validationErrors),
    [validationErrors]
  );

  useEffect(() => {
    onDirtyChange?.(isDirty);
    return () => {
      onDirtyChange?.(false);
    };
  }, [isDirty, onDirtyChange]);

  useEffect(() => {
    if (!justSaved) return;
    const timer = window.setTimeout(() => setJustSaved(false), 2600);
    return () => window.clearTimeout(timer);
  }, [justSaved]);

  // Focus the invalid field after switching to its category.
  useEffect(() => {
    if (!pendingFocusField) return;
    const targetRef =
      pendingFocusField === "download_path"
        ? downloadPathInputRef
        : pendingFocusField === "filename_template"
          ? filenameTemplateInputRef
          : pendingFocusField === "max_concurrent"
            ? maxConcurrentInputRef
            : pendingFocusField === "file_download_concurrency"
              ? fileConcurrencyInputRef
              : pendingFocusField === "speed_limit_kbps"
                ? speedLimitInputRef
                : fragmentInputRef;
    targetRef.current?.focus();
    setPendingFocusField(null);
  }, [activeCategory, pendingFocusField]);

  const updateDraft = useCallback(
    (
      updater: (prev: SettingsDraft) => SettingsDraft,
      clearField?: keyof SettingsValidationErrors
    ) => {
      setHasUserEdited(true);
      setJustSaved(false);
      setSaveError(null);
      setDraft(updater);
      if (clearField) {
        setValidationErrors((prev) => {
          if (!prev[clearField]) return prev;
          const next = { ...prev };
          delete next[clearField];
          return next;
        });
      }
    },
    []
  );

  const handleChoosePath = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择下载目录",
    });
    if (typeof selected === "string") {
      updateDraft(
        (prev) => ({
          ...prev,
          config: { ...prev.config, download_path: selected },
        }),
        "download_path"
      );
    }
  };

  const handleResetDraft = () => {
    setDraft(createSettingsDraft(config));
    setValidationErrors({});
    setSaveError(null);
    setJustSaved(false);
    setHasUserEdited(false);
  };

  const handleSave = useCallback(async () => {
    if (isSaving) return;
    const { errors, resolvedConfig } = validateSettingsDraft(draft);
    setValidationErrors(errors);

    if (!resolvedConfig) {
      const firstError = getFirstErrorField(errors);
      if (firstError) {
        setActiveCategory(firstError.category);
        setPendingFocusField(firstError.field);
      }
      return;
    }

    setIsSaving(true);
    setSaveError(null);
    try {
      await saveConfig(resolvedConfig);
      setDraft(createSettingsDraft(resolvedConfig));
      setHasUserEdited(false);
      setJustSaved(true);
    } catch (error) {
      setSaveError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsSaving(false);
    }
  }, [draft, isSaving, saveConfig]);

  const handleRequestClose = useCallback(() => {
    if (!isDirty) {
      onClose();
      return;
    }
    confirmAction({
      title: "放弃未保存的更改？",
      description: "当前设置尚未保存，返回后这些修改将会丢失。",
      confirmLabel: "放弃更改",
      onConfirm: onClose,
    });
  }, [confirmAction, isDirty, onClose]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (isDirty || Object.keys(validationErrors).length > 0) {
          void handleSave();
        }
      } else if (event.key === "Escape") {
        const activeTag = document.activeElement?.tagName;
        if (activeTag === "DIALOG") return;
        event.preventDefault();
        handleRequestClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [handleRequestClose, handleSave, isDirty, validationErrors]);

  const handleUpdateYtdlp = async () => {
    if (isUpdatingEngine) return;
    setIsUpdatingEngine(true);
    setEngineUpdateStatus(null);
    try {
      setEngineUpdateStatus(formatEngineUpdateSuccess(await updateYtdlp()));
    } catch (error) {
      setEngineUpdateStatus(formatEngineUpdateError(error));
    } finally {
      setIsUpdatingEngine(false);
    }
  };

  const handleAppUpdate = async () => {
    if (isAppUpdating) return;
    setIsAppUpdating(true);
    setAppUpdateStatus(null);
    setAppUpdateNotes(null);
    try {
      const result = await installAppUpdate((text) =>
        setAppUpdateStatus({ kind: "info", text })
      );
      setAppUpdateStatus({ kind: "success", text: result.message });
      if (result.status === "installed") {
        setAppUpdateNotes(result.notes);
      }
    } catch (error) {
      setAppUpdateStatus({
        kind: "error",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setIsAppUpdating(false);
    }
  };

  const activeCategoryMeta =
    CATEGORIES.find((item) => item.id === activeCategory) ?? CATEGORIES[0];
  const filenamePreview = useMemo(
    () => previewFilenameTemplate(draft.config.filename_template),
    [draft.config.filename_template]
  );
  const proxyActive = draft.config.proxy.trim().length > 0;

  return (
    <div className="flex min-h-0 flex-1 overflow-hidden bg-background">
      {/* Left Navigation Rail (Level 1) */}
      <aside className="flex w-48 shrink-0 flex-col border-r border-border/80 bg-secondary/55 sm:w-52">
        <div className="flex items-center justify-between px-3 pt-4 pb-2">
          <button
            type="button"
            onClick={handleRequestClose}
            className="inline-flex items-center gap-1.5 rounded-lg px-2 py-1 text-xs font-medium text-muted-foreground transition-colors hover:bg-card/80 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          >
            <ArrowLeft size={14} />
            返回
          </button>
        </div>

        <div className="px-5 pt-1 pb-3">
          <h2 className="font-editorial text-lg font-semibold tracking-tight text-foreground">
            设置
          </h2>
        </div>

        <nav
          aria-label="设置分类"
          role="tablist"
          aria-orientation="vertical"
          className="flex-1 space-y-1 px-2.5"
        >
          {CATEGORIES.map((category) => {
            const Icon = category.icon;
            const isActive = category.id === activeCategory;
            const hasError = errorCategories.has(category.id);
            const hasChange = dirtyCategories.has(category.id);

            return (
              <button
                key={category.id}
                type="button"
                role="tab"
                id={`settings-tab-${category.id}`}
                aria-selected={isActive}
                aria-controls={`settings-panel-${category.id}`}
                onClick={() => setActiveCategory(category.id)}
                className={cn(
                  "flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-sm transition-colors duration-150",
                  "focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring",
                  isActive
                    ? "bg-card font-medium text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.06)] ring-1 ring-border/80"
                    : "text-muted-foreground hover:bg-card/60 hover:text-foreground"
                )}
              >
                <span className="flex items-center gap-2.5">
                  <Icon
                    size={16}
                    className={cn(
                      "shrink-0 transition-colors",
                      isActive ? "text-primary" : "text-muted-foreground"
                    )}
                  />
                  <span>{category.label}</span>
                </span>
                {hasError ? (
                  <span
                    className="h-2 w-2 shrink-0 rounded-full bg-destructive"
                    title="此分类存在填写错误"
                  />
                ) : hasChange ? (
                  <span
                    className="h-2 w-2 shrink-0 rounded-full bg-primary"
                    title="此分类有未保存更改"
                  />
                ) : null}
              </button>
            );
          })}
        </nav>

        <div className="flex h-14 shrink-0 items-center border-t px-5 text-xs text-muted-foreground tabular-nums">
          SuperDownloader {appVersion ? `v${appVersion}` : ""}
        </div>
      </aside>

      {/* Right Content Workspace (Level 2) */}
      <div className="flex min-w-0 flex-1 flex-col bg-background">
        <div
          id={`settings-panel-${activeCategory}`}
          role="tabpanel"
          aria-labelledby={`settings-tab-${activeCategory}`}
          className="min-h-0 flex-1 overflow-y-auto px-6 py-6 sm:px-8"
        >
          <div className="mx-auto max-w-2xl space-y-6">
            {/* Category Header */}
            <header className="space-y-1">
              <h2 className="font-editorial text-xl font-semibold tracking-tight text-foreground">
                {activeCategoryMeta.label}
              </h2>
              <p className="text-sm text-muted-foreground">
                {activeCategoryMeta.subtitle}
              </p>
            </header>

            {/* Panel 0: Appearance & Desktop */}
            {activeCategory === "appearance" && (
              <div className="space-y-6">
                <section className="space-y-2.5">
                  <h3 className="px-0.5 text-xs font-medium text-muted-foreground">
                    界面主题
                  </h3>
                  <div
                    role="radiogroup"
                    aria-label="界面主题"
                    className="grid gap-2.5 sm:grid-cols-3"
                  >
                    {THEME_OPTIONS.map((option) => {
                      const selected = (draft.config.theme ?? "system") === option.value;
                      return (
                        <button
                          key={option.value}
                          type="button"
                          role="radio"
                          aria-checked={selected}
                          onClick={() =>
                            updateDraft((prev) => ({
                              ...prev,
                              config: {
                                ...prev.config,
                                theme: option.value,
                              },
                            }))
                          }
                          className={cn(
                            "flex items-start justify-between gap-2.5 rounded-xl border p-3.5 text-left transition-colors duration-150",
                            "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                            selected
                              ? "border-primary bg-primary/[0.04]"
                              : "border-border bg-card hover:bg-accent/50"
                          )}
                        >
                          <div className="min-w-0">
                            <p className="text-sm font-medium text-foreground">
                              {option.label}
                            </p>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                              {option.description}
                            </p>
                          </div>
                          <span
                            aria-hidden="true"
                            className={cn(
                              "mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition-colors",
                              selected
                                ? "border-primary bg-primary text-primary-foreground"
                                : "border-muted-foreground/40 bg-background"
                            )}
                          >
                            {selected && <Check size={11} strokeWidth={3} />}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </section>

                <SectionGroup title="桌面常驻与提醒">
                  <div className="flex items-center justify-between gap-4 p-4">
                    <div className="min-w-0">
                      <p
                        id="close-to-tray-label"
                        className="text-sm font-medium text-foreground"
                      >
                        关闭窗口时最小化到系统托盘
                      </p>
                      <p className="mt-0.5 text-xs text-muted-foreground">
                        关闭主窗口后保持后台运行，方便浏览器扩展静默直下；可从菜单栏/托盘图标重新打开或退出
                      </p>
                    </div>
                    <ToggleSwitch
                      id="close-to-tray"
                      ariaLabelledBy="close-to-tray-label"
                      checked={draft.config.close_to_tray ?? true}
                      onChange={(checked) =>
                        updateDraft((prev) => ({
                          ...prev,
                          config: { ...prev.config, close_to_tray: checked },
                        }))
                      }
                    />
                  </div>

                  <div className="flex items-center justify-between gap-4 p-4">
                    <div className="min-w-0">
                      <p
                        id="notify-on-complete-label"
                        className="text-sm font-medium text-foreground"
                      >
                        下载完成或失败时发送系统通知
                      </p>
                      <p className="mt-0.5 text-xs text-muted-foreground">
                        单个任务或整个合集结束时弹出桌面通知提醒（多图与播放列表合并为一条汇总通知）
                      </p>
                    </div>
                    <ToggleSwitch
                      id="notify-on-complete"
                      ariaLabelledBy="notify-on-complete-label"
                      checked={draft.config.notify_on_complete ?? true}
                      onChange={(checked) =>
                        updateDraft((prev) => ({
                          ...prev,
                          config: { ...prev.config, notify_on_complete: checked },
                        }))
                      }
                    />
                  </div>

                  <div className="flex items-center justify-between gap-4 p-4">
                    <div className="min-w-0">
                      <p
                        id="clipboard-watch-label"
                        className="text-sm font-medium text-foreground"
                      >
                        剪贴板链接自动嗅探
                      </p>
                      <p className="mt-0.5 text-xs text-muted-foreground">
                        开启后，当窗口处于前台或切回应用时，自动识别剪贴板中新的媒体或磁力链接并在底部浮窗提示一键解析
                      </p>
                    </div>
                    <ToggleSwitch
                      id="clipboard-watch"
                      ariaLabelledBy="clipboard-watch-label"
                      checked={draft.config.clipboard_watch ?? false}
                      onChange={(checked) =>
                        updateDraft((prev) => ({
                          ...prev,
                          config: { ...prev.config, clipboard_watch: checked },
                        }))
                      }
                    />
                  </div>
                </SectionGroup>

                <section className="space-y-2.5">
                  <h3 className="px-0.5 text-xs font-medium text-muted-foreground">
                    界面语言 / Language
                  </h3>
                  <div
                    role="radiogroup"
                    aria-label="界面语言"
                    className="grid gap-2.5 sm:grid-cols-2"
                  >
                    {LANGUAGE_OPTIONS.map((option) => {
                      const selected =
                        (draft.config.language ?? "zh-CN") === option.value;
                      return (
                        <button
                          key={option.value}
                          type="button"
                          role="radio"
                          aria-checked={selected}
                          onClick={() =>
                            updateDraft((prev) => ({
                              ...prev,
                              config: {
                                ...prev.config,
                                language: option.value,
                              },
                            }))
                          }
                          className={cn(
                            "flex items-start justify-between gap-2.5 rounded-xl border p-3.5 text-left transition-colors duration-150",
                            "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                            selected
                              ? "border-primary bg-primary/[0.04]"
                              : "border-border bg-card hover:bg-accent/50"
                          )}
                        >
                          <div className="min-w-0">
                            <p className="text-sm font-medium text-foreground">
                              {option.label}
                            </p>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                              {option.description}
                            </p>
                          </div>
                          <span
                            aria-hidden="true"
                            className={cn(
                              "mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition-colors",
                              selected
                                ? "border-primary bg-primary text-primary-foreground"
                                : "border-muted-foreground/40 bg-background"
                            )}
                          >
                            {selected && <Check size={11} strokeWidth={3} />}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </section>
              </div>
            )}

            {/* Panel 1: Storage & Format */}
            {activeCategory === "storage" && (
              <div className="space-y-6">
                <SectionGroup title="存储与命名">
                  {/* Download path */}
                  <div className="space-y-2.5 p-4">
                    <div>
                      <label
                        htmlFor="settings-download-path"
                        className="block text-sm font-medium text-foreground"
                      >
                        下载目录
                      </label>
                      <p className="mt-0.5 text-xs text-muted-foreground">
                        视频、图片与直链文件下载完成后的默认保存位置
                      </p>
                    </div>
                    <div className="flex gap-2">
                      <input
                        ref={downloadPathInputRef}
                        id="settings-download-path"
                        type="text"
                        value={draft.config.download_path}
                        onChange={(event) =>
                          updateDraft(
                            (prev) => ({
                              ...prev,
                              config: {
                                ...prev.config,
                                download_path: event.target.value,
                              },
                            }),
                            "download_path"
                          )
                        }
                        aria-invalid={Boolean(validationErrors.download_path)}
                        aria-describedby={
                          validationErrors.download_path
                            ? "download-path-error"
                            : undefined
                        }
                        placeholder="选择下载目录..."
                        className={cn(
                          "min-w-0 flex-1 rounded-lg border bg-background px-3 py-2 text-sm outline-none transition-colors",
                          validationErrors.download_path
                            ? "border-destructive focus:border-destructive"
                            : "focus:border-primary focus:ring-2 focus:ring-primary/20"
                        )}
                      />
                      <button
                        type="button"
                        onClick={() => void handleChoosePath()}
                        className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border bg-background px-3 py-2 text-sm font-medium text-foreground transition-colors hover:bg-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                      >
                        <FolderOpen size={15} className="text-muted-foreground" />
                        浏览
                      </button>
                    </div>
                    {validationErrors.download_path && (
                      <p
                        id="download-path-error"
                        role="alert"
                        className="text-xs text-destructive"
                      >
                        {validationErrors.download_path}
                      </p>
                    )}
                  </div>

                  {/* Filename template */}
                  <div className="space-y-2.5 p-4">
                    <div className="flex flex-wrap items-baseline justify-between gap-2">
                      <div>
                        <label
                          htmlFor="settings-filename-template"
                          className="block text-sm font-medium text-foreground"
                        >
                          文件名模板
                        </label>
                        <p className="mt-0.5 text-xs text-muted-foreground">
                          支持 yt-dlp 占位符，点击下方标签可快速追加
                        </p>
                      </div>
                      <span className="max-w-full truncate text-xs text-muted-foreground">
                        预览：
                        <span className="font-medium text-foreground">
                          {filenamePreview}
                        </span>
                      </span>
                    </div>

                    <input
                      ref={filenameTemplateInputRef}
                      id="settings-filename-template"
                      type="text"
                      value={draft.config.filename_template}
                      onChange={(event) =>
                        updateDraft(
                          (prev) => ({
                            ...prev,
                            config: {
                              ...prev.config,
                              filename_template: event.target.value,
                            },
                          }),
                          "filename_template"
                        )
                      }
                      aria-invalid={Boolean(validationErrors.filename_template)}
                      aria-describedby={
                        validationErrors.filename_template
                          ? "filename-template-error"
                          : undefined
                      }
                      className={cn(
                        "w-full rounded-lg border bg-background px-3 py-2 font-mono text-xs outline-none transition-colors",
                        validationErrors.filename_template
                          ? "border-destructive focus:border-destructive"
                          : "focus:border-primary focus:ring-2 focus:ring-primary/20"
                      )}
                    />

                    <div className="flex flex-wrap items-center gap-1.5">
                      {TEMPLATE_VARIABLES.map((item) => (
                        <button
                          key={item.token}
                          type="button"
                          onClick={() =>
                            updateDraft(
                              (prev) => ({
                                ...prev,
                                config: {
                                  ...prev.config,
                                  filename_template: insertTemplateVariable(
                                    prev.config.filename_template,
                                    item.token
                                  ),
                                },
                              }),
                              "filename_template"
                            )
                          }
                          title={`插入${item.label}变量`}
                          className="inline-flex items-center gap-1 rounded-md border bg-secondary/50 px-2 py-1 text-xs text-muted-foreground transition-colors hover:border-primary/40 hover:bg-accent hover:text-foreground"
                        >
                          <code className="font-mono text-[11px] text-foreground">
                            {item.token}
                          </code>
                          <span>{item.label}</span>
                        </button>
                      ))}
                    </div>

                    {validationErrors.filename_template && (
                      <p
                        id="filename-template-error"
                        role="alert"
                        className="text-xs text-destructive"
                      >
                        {validationErrors.filename_template}
                      </p>
                    )}
                  </div>
                </SectionGroup>

                {/* Default format */}
                <section className="space-y-2.5">
                  <div>
                    <h3
                      id="default-format-heading"
                      className="text-xs font-medium text-muted-foreground"
                    >
                      默认下载格式
                    </h3>
                  </div>
                  <div
                    role="radiogroup"
                    aria-labelledby="default-format-heading"
                    className="grid grid-cols-1 gap-2.5 sm:grid-cols-2"
                  >
                    {FORMAT_OPTIONS.map((option) => {
                      const selected =
                        draft.config.default_format === option.value;
                      return (
                        <button
                          key={option.value}
                          type="button"
                          role="radio"
                          aria-checked={selected}
                          onClick={() =>
                            updateDraft((prev) => ({
                              ...prev,
                              config: {
                                ...prev.config,
                                default_format: option.value,
                              },
                            }))
                          }
                          className={cn(
                            "flex items-start justify-between gap-3 rounded-xl border p-3.5 text-left transition-colors duration-150",
                            "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                            selected
                              ? "border-primary bg-primary/[0.04]"
                              : "border-border bg-card hover:bg-accent/50"
                          )}
                        >
                          <div className="min-w-0">
                            <p className="text-sm font-medium text-foreground">
                              {option.label}
                            </p>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                              {option.description}
                            </p>
                          </div>
                          <span
                            aria-hidden="true"
                            className={cn(
                              "mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition-colors",
                              selected
                                ? "border-primary bg-primary text-primary-foreground"
                                : "border-muted-foreground/40 bg-background"
                            )}
                          >
                            {selected && <Check size={11} strokeWidth={3} />}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </section>

                <section className="space-y-2.5">
                  <h3 className="px-0.5 text-xs font-medium text-muted-foreground">
                    自动分类归档
                  </h3>
                  <div
                    role="radiogroup"
                    aria-label="自动分类归档"
                    className="grid gap-2.5 sm:grid-cols-2"
                  >
                    {ORGANIZE_MODE_OPTIONS.map((option) => {
                      const currentMode =
                        draft.config.organize_mode === "none"
                          ? ""
                          : (draft.config.organize_mode ?? "");
                      const selected = currentMode === option.value;
                      return (
                        <button
                          key={option.value || "none"}
                          type="button"
                          role="radio"
                          aria-checked={selected}
                          onClick={() =>
                            updateDraft((prev) => ({
                              ...prev,
                              config: {
                                ...prev.config,
                                organize_mode: option.value,
                              },
                            }))
                          }
                          className={cn(
                            "flex items-start justify-between gap-3 rounded-xl border p-3.5 text-left transition-colors duration-150",
                            "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                            selected
                              ? "border-primary bg-primary/[0.04]"
                              : "border-border bg-card hover:bg-accent/50"
                          )}
                        >
                          <div className="min-w-0">
                            <p className="text-sm font-medium text-foreground">
                              {option.label}
                            </p>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                              {option.description}
                            </p>
                          </div>
                          <span
                            aria-hidden="true"
                            className={cn(
                              "mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition-colors",
                              selected
                                ? "border-primary bg-primary text-primary-foreground"
                                : "border-muted-foreground/40 bg-background"
                            )}
                          >
                            {selected && <Check size={11} strokeWidth={3} />}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </section>

                <section className="space-y-2.5">
                  <h3 className="px-0.5 text-xs font-medium text-muted-foreground">
                    BT 下载引擎
                  </h3>
                  <div
                    role="radiogroup"
                    aria-label="BT 下载引擎"
                    className="grid gap-2.5 sm:grid-cols-3"
                  >
                    {TORRENT_ENGINE_OPTIONS.map((option) => {
                      const selected =
                        (draft.config.torrent_engine_preference ?? "auto") ===
                        option.value;
                      return (
                        <button
                          key={option.value}
                          type="button"
                          role="radio"
                          aria-checked={selected}
                          onClick={() =>
                            updateDraft((prev) => ({
                              ...prev,
                              config: {
                                ...prev.config,
                                torrent_engine_preference: option.value,
                              },
                            }))
                          }
                          className={cn(
                            "flex items-start justify-between gap-2.5 rounded-xl border p-3.5 text-left transition-colors duration-150",
                            "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                            selected
                              ? "border-primary bg-primary/[0.04]"
                              : "border-border bg-card hover:bg-accent/50"
                          )}
                        >
                          <div className="min-w-0">
                            <p className="text-sm font-medium text-foreground">
                              {option.label}
                            </p>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                              {option.description}
                            </p>
                          </div>
                          <span
                            aria-hidden="true"
                            className={cn(
                              "mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition-colors",
                              selected
                                ? "border-primary bg-primary text-primary-foreground"
                                : "border-muted-foreground/40 bg-background"
                            )}
                          >
                            {selected && <Check size={11} strokeWidth={3} />}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </section>
              </div>
            )}

            {/* Panel 2: Performance & Concurrency */}
            {activeCategory === "performance" && (
              <div className="space-y-6">
                <SectionGroup title="任务队列">
                  {/* Max concurrent */}
                  <div className="p-4">
                    <div className="flex flex-wrap items-center justify-between gap-4">
                      <div className="min-w-0 flex-1">
                        <label
                          htmlFor="max-concurrent-downloads"
                          className="block text-sm font-medium text-foreground"
                        >
                          最大同时下载数
                        </label>
                        <p
                          id="max-concurrent-help"
                          className="mt-0.5 text-xs text-muted-foreground"
                        >
                          队列中允许同时执行的视频、图片与文件任务上限（
                          {MIN_CONCURRENT_DOWNLOADS}–{MAX_CONCURRENT_DOWNLOADS}）
                        </p>
                      </div>
                      <NumericStepper
                        inputRef={maxConcurrentInputRef}
                        id="max-concurrent-downloads"
                        name="max_concurrent"
                        value={draft.maxConcurrentText}
                        min={MIN_CONCURRENT_DOWNLOADS}
                        max={MAX_CONCURRENT_DOWNLOADS}
                        error={validationErrors.max_concurrent}
                        describedBy={
                          validationErrors.max_concurrent
                            ? "max-concurrent-help max-concurrent-error"
                            : "max-concurrent-help"
                        }
                        onChange={(nextValue) =>
                          updateDraft(
                            (prev) => ({
                              ...prev,
                              maxConcurrentText: nextValue,
                            }),
                            "max_concurrent"
                          )
                        }
                      />
                    </div>
                    {validationErrors.max_concurrent && (
                      <p
                        id="max-concurrent-error"
                        role="alert"
                        className="mt-2 text-xs text-destructive"
                      >
                        {validationErrors.max_concurrent}
                      </p>
                    )}
                  </div>
                </SectionGroup>

                <SectionGroup title="单任务并行加速">
                  {/* Direct file parallel connections */}
                  <div className="space-y-3 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-4">
                      <div className="min-w-0 flex-1">
                        <label
                          htmlFor="file-download-concurrency"
                          className="block text-sm font-medium text-foreground"
                        >
                          文件下载并行连接数
                        </label>
                        <p
                          id="file-concurrency-help"
                          className="mt-0.5 text-xs text-muted-foreground"
                        >
                          适用于支持断点续传的直链文件。可填 {MIN_FILE_CONNECTIONS}–
                          {MAX_FILE_CONNECTIONS}，1 为单路下载，服务端不支持时自动回退单路。
                        </p>
                      </div>
                      <NumericStepper
                        inputRef={fileConcurrencyInputRef}
                        id="file-download-concurrency"
                        name="file_download_concurrency"
                        value={draft.fileConcurrencyText}
                        min={MIN_FILE_CONNECTIONS}
                        max={MAX_FILE_CONNECTIONS}
                        error={validationErrors.file_download_concurrency}
                        describedBy={
                          validationErrors.file_download_concurrency
                            ? "file-concurrency-help file-concurrency-error"
                            : "file-concurrency-help"
                        }
                        onChange={(nextValue) =>
                          updateDraft(
                            (prev) => ({
                              ...prev,
                              fileConcurrencyText: nextValue,
                            }),
                            "file_download_concurrency"
                          )
                        }
                      />
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="mr-1 text-xs text-muted-foreground">
                        常用预设：
                      </span>
                      {FILE_CONNECTION_PRESETS.map((preset) => {
                        const isSelected =
                          draft.fileConcurrencyText.trim() === String(preset);
                        return (
                          <button
                            key={preset}
                            type="button"
                            onClick={() =>
                              updateDraft(
                                (prev) => ({
                                  ...prev,
                                  fileConcurrencyText: String(preset),
                                }),
                                "file_download_concurrency"
                              )
                            }
                            className={cn(
                              "rounded-md border px-2.5 py-1 text-xs font-medium tabular-nums transition-colors",
                              isSelected
                                ? "border-primary bg-primary/10 text-primary"
                                : "bg-background text-muted-foreground hover:bg-accent hover:text-foreground"
                            )}
                          >
                            {preset} 路
                          </button>
                        );
                      })}
                    </div>

                    {validationErrors.file_download_concurrency && (
                      <p
                        id="file-concurrency-error"
                        role="alert"
                        className="text-xs text-destructive"
                      >
                        {validationErrors.file_download_concurrency}
                      </p>
                    )}
                  </div>

                  {/* Video fragment concurrency */}
                  <div className="space-y-3 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-4">
                      <div className="min-w-0 flex-1">
                        <label
                          htmlFor="video-fragment-concurrency"
                          className="block text-sm font-medium text-foreground"
                        >
                          视频分片并行数
                        </label>
                        <p
                          id="video-fragment-help"
                          className="mt-0.5 text-xs text-muted-foreground"
                        >
                          适用于 DASH 和原生 HLS。可填 {MIN_VIDEO_FRAGMENTS}–
                          {MAX_VIDEO_FRAGMENTS}，1 为单路下载。
                        </p>
                      </div>
                      <NumericStepper
                        inputRef={fragmentInputRef}
                        id="video-fragment-concurrency"
                        name="video_fragment_concurrency"
                        value={draft.fragmentConcurrencyText}
                        min={MIN_VIDEO_FRAGMENTS}
                        max={MAX_VIDEO_FRAGMENTS}
                        error={validationErrors.video_fragment_concurrency}
                        describedBy={
                          validationErrors.video_fragment_concurrency
                            ? "video-fragment-help video-fragment-error"
                            : "video-fragment-help"
                        }
                        onChange={(nextValue) =>
                          updateDraft(
                            (prev) => ({
                              ...prev,
                              fragmentConcurrencyText: nextValue,
                            }),
                            "video_fragment_concurrency"
                          )
                        }
                      />
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="mr-1 text-xs text-muted-foreground">
                        常用预设：
                      </span>
                      {FRAGMENT_PRESETS.map((preset) => {
                        const isSelected =
                          draft.fragmentConcurrencyText.trim() ===
                          String(preset);
                        return (
                          <button
                            key={preset}
                            type="button"
                            onClick={() =>
                              updateDraft(
                                (prev) => ({
                                  ...prev,
                                  fragmentConcurrencyText: String(preset),
                                }),
                                "video_fragment_concurrency"
                              )
                            }
                            className={cn(
                              "rounded-md border px-2.5 py-1 text-xs font-medium tabular-nums transition-colors",
                              isSelected
                                ? "border-primary bg-primary/10 text-primary"
                                : "bg-background text-muted-foreground hover:bg-accent hover:text-foreground"
                            )}
                          >
                            {preset} 路
                          </button>
                        );
                      })}
                    </div>

                    {validationErrors.video_fragment_concurrency && (
                      <p
                        id="video-fragment-error"
                        role="alert"
                        className="text-xs text-destructive"
                      >
                        {validationErrors.video_fragment_concurrency}
                      </p>
                    )}
                  </div>
                </SectionGroup>

                <SectionGroup title="带宽限速">
                  <div className="space-y-3 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-4">
                      <div className="min-w-0 flex-1">
                        <label
                          htmlFor="speed-limit-kbps"
                          className="block text-sm font-medium text-foreground"
                        >
                          单任务下载限速（KB/s）
                        </label>
                        <p
                          id="speed-limit-help"
                          className="mt-0.5 text-xs text-muted-foreground"
                        >
                          适用于视频、图片及多线程文件直链下载，避免打满带宽。填 {MIN_SPEED_LIMIT_KBPS} 表示不限速（上限 {MAX_SPEED_LIMIT_KBPS} KB/s）。
                        </p>
                      </div>
                      <div className="flex items-center gap-1.5">
                        <input
                          ref={speedLimitInputRef}
                          id="speed-limit-kbps"
                          name="speed_limit_kbps"
                          type="text"
                          inputMode="numeric"
                          autoComplete="off"
                          value={draft.speedLimitText}
                          onChange={(event) =>
                            updateDraft(
                              (prev) => ({
                                ...prev,
                                speedLimitText: event.target.value,
                              }),
                              "speed_limit_kbps"
                            )
                          }
                          aria-describedby={
                            validationErrors.speed_limit_kbps
                              ? "speed-limit-help speed-limit-error"
                              : "speed-limit-help"
                          }
                          aria-invalid={Boolean(validationErrors.speed_limit_kbps)}
                          className={cn(
                            "h-9 w-28 rounded-lg border bg-background px-2.5 text-right text-sm font-medium tabular-nums outline-none transition-colors",
                            validationErrors.speed_limit_kbps
                              ? "border-destructive"
                              : "focus:border-primary focus:ring-2 focus:ring-primary/20"
                          )}
                        />
                        <span className="text-xs text-muted-foreground">KB/s</span>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="mr-1 text-xs text-muted-foreground">
                        常用预设：
                      </span>
                      {SPEED_LIMIT_PRESETS.map((preset) => {
                        const isSelected =
                          draft.speedLimitText.trim() === String(preset.value);
                        return (
                          <button
                            key={preset.value}
                            type="button"
                            onClick={() =>
                              updateDraft(
                                (prev) => ({
                                  ...prev,
                                  speedLimitText: String(preset.value),
                                }),
                                "speed_limit_kbps"
                              )
                            }
                            className={cn(
                              "rounded-md border px-2.5 py-1 text-xs font-medium tabular-nums transition-colors",
                              isSelected
                                ? "border-primary bg-primary/10 text-primary"
                                : "bg-background text-muted-foreground hover:bg-accent hover:text-foreground"
                            )}
                          >
                            {preset.label}
                          </button>
                        );
                      })}
                    </div>

                    {validationErrors.speed_limit_kbps && (
                      <p
                        id="speed-limit-error"
                        role="alert"
                        className="text-xs text-destructive"
                      >
                        {validationErrors.speed_limit_kbps}
                      </p>
                    )}
                  </div>
                </SectionGroup>

                <SectionGroup title="队列策略与自动化">
                  <QueuePolicyCard
                    config={draft.config}
                    onPatch={(patch) =>
                      setDraft((current) => ({
                        ...current,
                        config: { ...current.config, ...patch },
                      }))
                    }
                  />
                </SectionGroup>
              </div>
            )}

            {/* Panel 3: Network & Authentication */}
            {activeCategory === "network" && (
              <div className="space-y-6">
                <SectionGroup title="网络代理">
                  <div className="space-y-2.5 p-4">
                    <div className="flex items-center justify-between gap-3">
                      <label
                        htmlFor="settings-proxy"
                        className="text-sm font-medium text-foreground"
                      >
                        代理服务器地址
                      </label>
                      <span
                        className={cn(
                          "rounded-full px-2 py-0.5 text-[11px] font-medium",
                          proxyActive
                            ? "bg-primary/10 text-primary"
                            : "bg-muted text-muted-foreground"
                        )}
                      >
                        {proxyActive ? "已启用代理" : "直连"}
                      </span>
                    </div>

                    <div className="relative">
                      <input
                        id="settings-proxy"
                        type="text"
                        value={draft.config.proxy}
                        onChange={(event) =>
                          updateDraft((prev) => ({
                            ...prev,
                            config: {
                              ...prev.config,
                              proxy: event.target.value,
                            },
                          }))
                        }
                        placeholder="例如：http://127.0.0.1:7890 或 socks5://127.0.0.1:7890"
                        className="w-full rounded-lg border bg-background py-2 pl-3 pr-9 font-mono text-xs outline-none transition-colors focus:border-primary focus:ring-2 focus:ring-primary/20"
                      />
                      {proxyActive && (
                        <button
                          type="button"
                          onClick={() =>
                            updateDraft((prev) => ({
                              ...prev,
                              config: { ...prev.config, proxy: "" },
                            }))
                          }
                          aria-label="清除代理地址"
                          title="清除代理地址"
                          className="absolute right-2 top-1/2 -translate-y-1/2 rounded-md p-1 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                        >
                          <X size={14} />
                        </button>
                      )}
                    </div>

                    <p className="text-xs leading-relaxed text-muted-foreground">
                      访问 YouTube、X、Instagram 等需要代理的网站时填写，留空则不使用代理。
                    </p>
                  </div>
                </SectionGroup>

                <SectionGroup title="浏览器登录状态">
                  <div className="space-y-3 p-4">
                    <div>
                      <p
                        id="preferred-browser-heading"
                        className="text-sm font-medium text-foreground"
                      >
                        默认 Cookie 来源浏览器
                      </p>
                      <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                        解析需要登录或受年龄、会员限制的网站时，优先复用所选浏览器的登录状态。
                      </p>
                    </div>

                    <div
                      role="radiogroup"
                      aria-labelledby="preferred-browser-heading"
                      className="grid grid-cols-2 gap-2 sm:grid-cols-4"
                    >
                      {BROWSER_OPTIONS.map((option) => {
                        const selected =
                          draft.config.preferred_browser === option.value;
                        return (
                          <button
                            key={option.value || "ask"}
                            type="button"
                            role="radio"
                            aria-checked={selected}
                            onClick={() =>
                              updateDraft((prev) => ({
                                ...prev,
                                config: {
                                  ...prev.config,
                                  preferred_browser: option.value,
                                },
                              }))
                            }
                            className={cn(
                              "flex h-9 items-center justify-center rounded-lg border px-3 text-xs font-medium transition-colors duration-150",
                              "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                              selected
                                ? "border-primary bg-primary/[0.06] text-primary"
                                : "border-border bg-background text-muted-foreground hover:bg-accent hover:text-foreground"
                            )}
                          >
                            {option.label}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                </SectionGroup>

                <SectionGroup title="浏览器扩展（Chrome / Edge）">
                  <div className="space-y-3 p-4">
                    <div className="flex items-start gap-3">
                      <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
                        <Puzzle size={16} />
                      </div>
                      <div className="min-w-0 flex-1">
                        <p className="text-sm font-medium text-foreground">
                          网页内一键下载与登录同步扩展
                        </p>
                        <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                          在 B站、YouTube、抖音、小红书、X、Instagram、Threads、微博、TikTok、快手、Pinterest、Reddit 等网页中注入下载按钮，自动同步各平台登录会话，支持接管浏览器大文件多线程下载与网页 m3u8 / MP4 流媒体嗅探。
                        </p>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                      <button
                        type="button"
                        onClick={() => void handleConnectBrowserExtension("chrome")}
                        disabled={connectingBrowser !== null}
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg border bg-background px-3 text-xs font-medium text-foreground transition-colors hover:bg-accent disabled:opacity-50"
                      >
                        <Puzzle size={14} />
                        {connectingBrowser === "chrome" ? "正在连接 Chrome..." : "安装 / 连接 Chrome 扩展"}
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleConnectBrowserExtension("edge")}
                        disabled={connectingBrowser !== null}
                        className="inline-flex h-9 items-center gap-1.5 rounded-lg border bg-background px-3 text-xs font-medium text-foreground transition-colors hover:bg-accent disabled:opacity-50"
                      >
                        <Puzzle size={14} />
                        {connectingBrowser === "edge" ? "正在连接 Edge..." : "安装 / 连接 Edge 扩展"}
                      </button>
                    </div>

                    {bridgeSetupMessage && (
                      <p
                        className={cn(
                          "text-xs leading-relaxed",
                          bridgeSetupMessage.kind === "error"
                            ? "text-destructive"
                            : "text-muted-foreground"
                        )}
                      >
                        {bridgeSetupMessage.text}
                      </p>
                    )}

                    {bridgeExtensionDir && (
                      <div className="flex flex-col gap-2 rounded-lg border bg-muted/40 p-2.5 sm:flex-row sm:items-center sm:justify-between">
                        <div className="min-w-0 font-mono text-[11px] break-all text-foreground">
                          {bridgeExtensionDir}
                        </div>
                        <div className="flex shrink-0 items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => void handleCopyBridgeExtensionDir()}
                            className="inline-flex h-7 items-center gap-1 rounded-md border bg-background px-2 text-[11px] font-medium text-foreground transition-colors hover:bg-accent"
                          >
                            {bridgeDirCopied ? <Check size={12} /> : <Copy size={12} />}
                            {bridgeDirCopied ? "已复制" : "复制路径"}
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleRevealBridgeExtensionDir()}
                            className="inline-flex h-7 items-center gap-1 rounded-md border bg-background px-2 text-[11px] font-medium text-foreground transition-colors hover:bg-accent"
                          >
                            <FolderOpen size={12} />
                            定位文件夹
                          </button>
                        </div>
                      </div>
                    )}
                  </div>
                </SectionGroup>

                <SectionGroup title="按站点分流代理">
                  <ProxyRoutingCard
                    rules={draft.config.proxy_rules ?? []}
                    onChange={(rules) =>
                      setDraft((current) => ({
                        ...current,
                        config: { ...current.config, proxy_rules: rules },
                      }))
                    }
                  />
                </SectionGroup>
              </div>
            )}

            {/* Panel 4: Cross-device Sync & Automation */}
            {activeCategory === "sync" && (
              <div className="space-y-6">
                <SectionGroup title="手机端 Cookie 同步">
                  <MobileCookieSyncCard
                    onOpenExtensionSettings={() => setActiveCategory("network")}
                  />
                </SectionGroup>

                <SectionGroup title="跨端协同与数据备份">
                  <BackupSyncCard />
                </SectionGroup>

                <SectionGroup title="本地 API 与 Webhook 自动化">
                  <LocalApiCard
                    config={draft.config}
                    onPatch={(patch) =>
                      setDraft((current) => ({
                        ...current,
                        config: { ...current.config, ...patch },
                      }))
                    }
                  />
                </SectionGroup>
              </div>
            )}

            {/* Panel 5: Engine & App Updates */}
            {activeCategory === "updates" && (
              <div className="space-y-6">
                <SectionGroup title="下载引擎（yt-dlp）">
                  <div className="flex items-center justify-between gap-4 p-4">
                    <div className="min-w-0">
                      <label
                        id="auto-update-ytdlp-label"
                        htmlFor="auto-update-ytdlp"
                        className="block cursor-pointer text-sm font-medium text-foreground"
                      >
                        自动更新下载引擎
                      </label>
                      <p className="mt-0.5 text-xs text-muted-foreground">
                        保持 yt-dlp 处于最新状态以持续适配视频网站解析规则
                      </p>
                    </div>
                    <ToggleSwitch
                      id="auto-update-ytdlp"
                      ariaLabelledBy="auto-update-ytdlp-label"
                      checked={draft.config.auto_update_ytdlp}
                      onChange={(checked) =>
                        updateDraft((prev) => ({
                          ...prev,
                          config: {
                            ...prev.config,
                            auto_update_ytdlp: checked,
                          },
                        }))
                      }
                    />
                  </div>

                  <div className="space-y-2.5 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div className="min-w-0">
                        <p className="text-sm font-medium text-foreground">
                          手动检查引擎更新
                        </p>
                        <p className="mt-0.5 text-xs text-muted-foreground">
                          站点改版或需要获取最新规则时，可立即检查并更新 yt-dlp
                        </p>
                      </div>
                      <button
                        type="button"
                        onClick={() => void handleUpdateYtdlp()}
                        disabled={isUpdatingEngine}
                        className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border bg-background px-3 text-xs font-medium text-foreground transition-colors hover:bg-accent disabled:cursor-not-allowed disabled:opacity-60"
                      >
                        <RefreshCw
                          size={13}
                          className={isUpdatingEngine ? "animate-spin" : ""}
                        />
                        {isUpdatingEngine ? "检查中…" : "检查更新"}
                      </button>
                    </div>
                    {engineUpdateStatus && (
                      <div
                        role={engineUpdateStatus.kind === "error" ? "alert" : "status"}
                        aria-live="polite"
                        className={cn(
                          "flex items-start gap-2 rounded-lg border px-3 py-2 text-xs leading-relaxed",
                          engineUpdateStatus.kind === "success"
                            ? "border-success/25 bg-success/[0.08] text-success"
                            : "border-destructive/25 bg-destructive/[0.08] text-destructive"
                        )}
                      >
                        {engineUpdateStatus.kind === "success" ? (
                          <CheckCircle2 size={15} className="mt-0.5 shrink-0" />
                        ) : (
                          <AlertCircle size={15} className="mt-0.5 shrink-0" />
                        )}
                        <div className="min-w-0 space-y-0.5">
                          <p className="font-medium">{engineUpdateStatus.title}</p>
                          {engineUpdateStatus.detail && (
                            <p className="whitespace-pre-line break-words text-foreground/75">
                              {engineUpdateStatus.detail}
                            </p>
                          )}
                        </div>
                      </div>
                    )}
                  </div>
                </SectionGroup>

                <SectionGroup title="应用程序">
                  <div className="space-y-3 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-4">
                      <div className="flex items-center gap-3">
                        <img
                          src="/icon.png"
                          alt=""
                          className="h-10 w-10 shrink-0 rounded-xl"
                        />
                        <div className="min-w-0">
                          <p className="font-editorial text-sm font-semibold text-foreground">
                            SuperDownloader
                          </p>
                          <p className="mt-0.5 text-xs text-muted-foreground tabular-nums">
                            当前版本 {appVersion ?? "读取中"}
                          </p>
                        </div>
                      </div>
                      <button
                        type="button"
                        onClick={() => void handleAppUpdate()}
                        disabled={isAppUpdating}
                        className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border bg-background px-3 text-xs font-medium text-foreground transition-colors hover:bg-accent disabled:cursor-not-allowed disabled:opacity-60"
                      >
                        <RefreshCw
                          size={13}
                          className={isAppUpdating ? "animate-spin" : ""}
                        />
                        {isAppUpdating ? "更新中…" : "检查应用更新"}
                      </button>
                    </div>

                    {appUpdateStatus && (
                      <div
                        role={appUpdateStatus.kind === "error" ? "alert" : "status"}
                        aria-live="polite"
                        className={cn(
                          "flex items-start gap-2 rounded-lg border px-3 py-2 text-xs leading-relaxed",
                          appUpdateStatus.kind === "success"
                            ? "border-success/25 bg-success/[0.08] text-success"
                            : appUpdateStatus.kind === "error"
                              ? "border-destructive/25 bg-destructive/[0.08] text-destructive"
                              : "border-transparent bg-secondary/70 text-muted-foreground"
                        )}
                      >
                        {appUpdateStatus.kind === "success" && (
                          <CheckCircle2 size={15} className="mt-0.5 shrink-0" />
                        )}
                        {appUpdateStatus.kind === "error" && (
                          <AlertCircle size={15} className="mt-0.5 shrink-0" />
                        )}
                        <p
                          className={cn(
                            "min-w-0 break-words",
                            appUpdateStatus.kind !== "info" && "font-medium"
                          )}
                        >
                          {appUpdateStatus.text}
                        </p>
                      </div>
                    )}

                    {appUpdateNotes && (
                      <div className="border-t pt-3 text-xs">
                        <p className="font-medium text-foreground">更新说明</p>
                        <p className="mt-1 whitespace-pre-wrap leading-relaxed text-muted-foreground">
                          {appUpdateNotes}
                        </p>
                      </div>
                    )}
                  </div>
                </SectionGroup>
              </div>
            )}
          </div>
        </div>

        {/* Sticky Bottom Action Bar */}
        <div className="flex h-14 shrink-0 items-center border-t bg-background/95 px-6 sm:px-8">
          <div className="mx-auto flex w-full max-w-2xl items-center justify-between gap-3">
            <div className="flex min-w-0 items-center gap-2 text-xs">
              {saveError ? (
                <p role="alert" className="truncate text-destructive">
                  {saveError}
                </p>
              ) : justSaved ? (
                <p
                  role="status"
                  className="inline-flex items-center gap-1.5 font-medium text-success"
                >
                  <CheckCircle2 size={14} />
                  设置已保存
                </p>
              ) : isDirty ? (
                <span className="inline-flex items-center gap-1.5 text-muted-foreground">
                  <span className="h-1.5 w-1.5 rounded-full bg-primary" />
                  有未保存的更改
                </span>
              ) : (
                <span className="text-muted-foreground">当前配置已同步</span>
              )}
            </div>

            <div className="flex shrink-0 items-center gap-2">
              {isDirty && (
                <button
                  type="button"
                  onClick={handleResetDraft}
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-background px-3 text-xs font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                >
                  <RotateCcw size={13} />
                  还原
                </button>
              )}
              <button
                type="button"
                onClick={() => void handleSave()}
                disabled={
                  isSaving ||
                  (!isDirty && Object.keys(validationErrors).length === 0)
                }
                className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-primary px-3.5 text-xs font-medium text-primary-foreground transition-colors hover:bg-primary/90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:cursor-not-allowed disabled:opacity-45"
              >
                <Save size={13} />
                {isSaving ? "保存中…" : "保存设置"}
              </button>
            </div>
          </div>
        </div>
      </div>

      {confirmationDialog}
    </div>
  );
}
