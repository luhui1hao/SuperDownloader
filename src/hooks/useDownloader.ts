import { useEffect } from "react";
import { useDownloadStore } from "@/stores/downloadStore";

/**
 * Custom hook that initializes the download progress listener
 * and loads configuration on mount.
 */
export function useDownloader() {
  const {
    initProgressListener,
    initBrowserExtensionListener,
    loadConfig,
    refreshTasks,
  } = useDownloadStore();

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let unlistenBrowser: (() => void) | undefined;

    void loadConfig();
    void initProgressListener()
      .then(async (fn) => {
        if (disposed) {
          fn();
          return;
        }
        unlisten = fn;
        await refreshTasks();
      })
      .catch((error) => {
        console.error("Failed to initialize download listener:", error);
        if (!disposed) {
          void refreshTasks();
        }
      });

    void initBrowserExtensionListener()
      .then((fn) => {
        if (disposed) {
          fn();
          return;
        }
        unlistenBrowser = fn;
      })
      .catch((error) => {
        console.error("Failed to initialize browser extension listener:", error);
      });

    return () => {
      disposed = true;
      unlisten?.();
      unlistenBrowser?.();
    };
  }, [initBrowserExtensionListener, initProgressListener, loadConfig, refreshTasks]);

  useEffect(() => {
    const refresh = () => void refreshTasks();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refreshTasks]);

  return useDownloadStore();
}
