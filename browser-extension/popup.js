const COOKIE_SITE_ORDER = [
  { id: "bilibili", label: "哔哩哔哩" },
  { id: "youtube", label: "YouTube" },
  { id: "douyin", label: "抖音" },
  { id: "xiaohongshu", label: "小红书" },
  { id: "twitter", label: "X / Twitter" },
  { id: "instagram", label: "Instagram" },
  { id: "threads", label: "Threads" },
  { id: "weibo", label: "微博" },
  { id: "tiktok", label: "TikTok" },
  { id: "kuaishou", label: "快手" },
  { id: "pinterest", label: "Pinterest" },
  { id: "reddit", label: "Reddit" },
];

const connectionBadge = document.getElementById("connectionBadge");
const openAppBtn = document.getElementById("openAppBtn");
const siteLabel = document.getElementById("siteLabel");
const tabTitle = document.getElementById("tabTitle");
const tabUrl = document.getElementById("tabUrl");
const quickDownloadBtn = document.getElementById("quickDownloadBtn");
const quickBtnLabel = document.getElementById("quickBtnLabel");
const pickerBtn = document.getElementById("pickerBtn");
const feedbackText = document.getElementById("feedbackText");
const sniffedCard = document.getElementById("sniffedCard");
const sniffedCountLabel = document.getElementById("sniffedCountLabel");
const sniffedList = document.getElementById("sniffedList");
const clearSniffedBtn = document.getElementById("clearSniffedBtn");
const taskList = document.getElementById("taskList");
const activeCountLabel = document.getElementById("activeCountLabel");
const toggleDownloadTakeover = document.getElementById("toggleDownloadTakeover");
const takeoverThresholdRow = document.getElementById("takeoverThresholdRow");
const takeoverMinSizeSelect = document.getElementById("takeoverMinSizeSelect");
const toggleStreamSniffing = document.getElementById("toggleStreamSniffing");
const toggleQuickMode = document.getElementById("toggleQuickMode");
const toggleEnabled = document.getElementById("toggleEnabled");
const toggleFallback = document.getElementById("toggleFallback");
const currentSiteRow = document.getElementById("currentSiteRow");
const currentHostLabel = document.getElementById("currentHostLabel");
const toggleCurrentSite = document.getElementById("toggleCurrentSite");
const cookieGrid = document.getElementById("cookieGrid");
const syncNowBtn = document.getElementById("syncNowBtn");

let activeTabId = null;
let activeTabUrl = "";
let activeTabTitle = "";
let activeHost = "";
let pollHandle = null;
let currentSettings = {
  enabled: true,
  fallbackEnabled: true,
  clickMode: "quick",
  disabledHosts: [],
  downloadTakeover: true,
  takeoverMinSizeMb: 50,
  streamSniffing: true,
};

function sendMessage(message) {
  return new Promise((resolve) => {
    chrome.runtime.sendMessage(message, (response) => {
      if (chrome.runtime.lastError) {
        resolve({ ok: false, message: chrome.runtime.lastError.message });
        return;
      }
      resolve(response || { ok: false });
    });
  });
}

function showFeedback(text, kind) {
  feedbackText.hidden = false;
  feedbackText.textContent = text;
  feedbackText.className = `feedback ${kind === "error" ? "is-error" : "is-success"}`;
}

function renderBridgeStatus(bridge) {
  if (!bridge) {
    connectionBadge.textContent = "未连接";
    connectionBadge.className = "badge badge-error";
    return;
  }
  if (bridge.connected && bridge.appRunning) {
    connectionBadge.textContent = "运行中";
    connectionBadge.className = "badge badge-success";
    return;
  }
  if (bridge.connected) {
    connectionBadge.textContent = "已就绪 · 自动启动";
    connectionBadge.className = "badge badge-warn";
    return;
  }
  connectionBadge.textContent = "未注册桥接";
  connectionBadge.className = "badge badge-error";
  if (bridge.error) {
    showFeedback(bridge.error, "error");
  }
}

function renderSettings(settings) {
  currentSettings = settings;
  toggleDownloadTakeover.checked = settings.downloadTakeover !== false;
  takeoverThresholdRow.hidden = settings.downloadTakeover === false;
  const thresholdValue = String(settings.takeoverMinSizeMb || 50);
  if (
    Array.from(takeoverMinSizeSelect.options).some((opt) => opt.value === thresholdValue)
  ) {
    takeoverMinSizeSelect.value = thresholdValue;
  }
  toggleStreamSniffing.checked = settings.streamSniffing !== false;
  toggleQuickMode.checked = settings.clickMode !== "picker";
  toggleEnabled.checked = settings.enabled;
  toggleFallback.checked = settings.fallbackEnabled;
  if (activeHost) {
    currentSiteRow.hidden = false;
    currentHostLabel.textContent = activeHost;
    toggleCurrentSite.checked = !settings.disabledHosts.includes(activeHost);
  }
}

function formatByteSize(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "";
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}

function renderSniffedStreams(streams) {
  const list = Array.isArray(streams) ? streams : [];
  if (list.length === 0) {
    sniffedCard.hidden = true;
    sniffedList.replaceChildren();
    return;
  }
  sniffedCard.hidden = false;
  sniffedCountLabel.textContent = `${list.length} 个流`;
  const fragment = document.createDocumentFragment();
  for (const stream of list.slice(0, 8)) {
    const row = document.createElement("div");
    row.className = "sniffed-item";

    const info = document.createElement("div");
    info.className = "sniffed-info";

    const topLine = document.createElement("div");
    topLine.className = "sniffed-top";

    const typeBadge = document.createElement("span");
    typeBadge.className = "stream-badge";
    typeBadge.textContent = stream.label || stream.streamType || "MEDIA";

    const nameSpan = document.createElement("span");
    nameSpan.className = "sniffed-name";
    nameSpan.textContent = stream.name || stream.url;
    nameSpan.title = stream.url;

    topLine.append(typeBadge, nameSpan);

    const meta = document.createElement("div");
    meta.className = "sniffed-meta";
    const metaParts = [stream.host];
    const sizeText = formatByteSize(stream.sizeBytes);
    if (sizeText) metaParts.push(sizeText);
    meta.textContent = metaParts.filter(Boolean).join(" · ");

    info.append(topLine, meta);

    const dlBtn = createMiniButton("下载", async () => {
      dlBtn.disabled = true;
      dlBtn.textContent = "发送中";
      const result = await sendMessage({
        type: "quickDownload",
        url: stream.url,
        title: activeTabTitle || stream.name,
        source: "stream-sniffer",
        referer: stream.referer || activeTabUrl || undefined,
      });
      dlBtn.disabled = false;
      dlBtn.textContent = "下载";
      if (result?.ok) {
        showFeedback(result.message || "已加入媒体流下载队列", "success");
        void refreshTasks();
      } else {
        showFeedback(result?.message || "发送失败，请检查桌面端连接", "error");
      }
    });

    row.append(info, dlBtn);
    fragment.append(row);
  }
  sniffedList.replaceChildren(fragment);
}

function renderCookieSync(cookieSync) {
  const summary = cookieSync || {};
  cookieGrid.replaceChildren();
  for (const site of COOKIE_SITE_ORDER) {
    const info = summary[site.id];
    const pill = document.createElement("div");
    pill.className = "cookie-pill";

    const name = document.createElement("span");
    name.className = "cookie-name";
    name.textContent = site.label;

    const state = document.createElement("span");
    state.className = "cookie-state";
    if (info && info.count > 0 && info.synced) {
      state.textContent = "已同步";
      state.classList.add("is-ready");
    } else if (info && info.count === 0) {
      state.textContent = "未登录";
    } else {
      state.textContent = "待同步";
    }

    pill.append(name, state);
    cookieGrid.append(pill);
  }
}

function createMiniButton(label, onClick, extraClass = "") {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = `mini-btn${extraClass ? ` ${extraClass}` : ""}`;
  btn.textContent = label;
  btn.addEventListener("click", onClick);
  return btn;
}

function statusMeta(task) {
  switch (task.status) {
    case "Pending":
      return { text: task.speed || "排队中", cls: "active" };
    case "Downloading":
      return { text: `${Math.round(task.progress || 0)}%`, cls: "active" };
    case "Completed":
      return { text: "已完成", cls: "completed" };
    case "Failed":
      return { text: "失败", cls: "failed" };
    case "Cancelled":
      return { text: "已取消", cls: "muted" };
    case "Paused":
      return { text: "已暂停", cls: "muted" };
    default:
      return { text: task.status || "", cls: "muted" };
  }
}

function renderTasks(tasks, activeCount) {
  const list = Array.isArray(tasks) ? tasks : [];
  activeCountLabel.textContent =
    activeCount > 0 ? `${activeCount} 进行中` : `最近 ${list.length} 条`;

  if (list.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty-hint";
    empty.textContent = "暂无下载任务，点击网页上的下载按钮即可静默开下";
    taskList.replaceChildren(empty);
    return;
  }

  const fragment = document.createDocumentFragment();
  for (const task of list.slice(0, 8)) {
    const item = document.createElement("div");
    item.className = "task-item";

    const top = document.createElement("div");
    top.className = "task-top";

    const title = document.createElement("span");
    title.className = "task-title";
    title.textContent = task.title || task.url;
    title.title = task.title || task.url;

    const st = statusMeta(task);
    const pill = document.createElement("span");
    pill.className = `task-state ${st.cls}`;
    pill.textContent = st.text;

    top.append(title, pill);
    item.append(top);

    const isActive = task.status === "Pending" || task.status === "Downloading";
    if (isActive) {
      const track = document.createElement("div");
      track.className = "progress-track";
      const bar = document.createElement("div");
      const pct = Math.max(0, Math.min(100, Number(task.progress || 0)));
      if (task.status === "Pending" || pct <= 0) {
        bar.className = "progress-bar indeterminate";
      } else {
        bar.className = "progress-bar";
        bar.style.width = `${pct}%`;
      }
      track.append(bar);
      item.append(track);
    }

    const bottom = document.createElement("div");
    bottom.className = "task-bottom";

    const meta = document.createElement("span");
    meta.className = "task-meta";
    if (task.status === "Failed") {
      meta.classList.add("is-error");
      meta.textContent = task.error || "下载失败";
      meta.title = task.error || "";
    } else if (task.status === "Downloading") {
      const parts = [];
      if (task.speed) parts.push(task.speed);
      if (task.eta) parts.push(`剩余 ${task.eta}`);
      meta.textContent = parts.join(" · ") || "下载中...";
    } else if (task.status === "Pending") {
      meta.textContent = task.speed || "等待开始...";
    } else if (task.status === "Completed") {
      meta.textContent = task.fileMissing ? "文件已移动或删除" : "点击右侧打开文件";
    } else {
      meta.textContent = task.taskType || "";
    }

    const actions = document.createElement("div");
    actions.className = "task-actions";

    if (isActive) {
      actions.append(
        createMiniButton(
          "取消",
          async () => {
            await sendMessage({ type: "taskAction", action: "cancel", taskId: task.id });
            void refreshTasks();
          },
          "danger"
        )
      );
    } else if (task.status === "Completed" && !task.fileMissing) {
      actions.append(
        createMiniButton("打开", () => {
          void sendMessage({ type: "taskAction", action: "open", taskId: task.id });
        }),
        createMiniButton("文件夹", () => {
          void sendMessage({ type: "taskAction", action: "reveal", taskId: task.id });
        })
      );
    } else if (task.status === "Failed" || task.status === "Cancelled") {
      actions.append(
        createMiniButton("重试", async () => {
          await sendMessage({ type: "taskAction", action: "retry", taskId: task.id });
          void refreshTasks();
        }),
        createMiniButton("选画质", () => {
          void sendMessage({
            type: "openInSuperDownloader",
            url: task.url,
            source: "popup-retry",
          });
        })
      );
    }

    bottom.append(meta, actions);
    item.append(bottom);
    fragment.append(item);
  }

  taskList.replaceChildren(fragment);
}

function detectSiteChip(host) {
  const value = host.toLowerCase();
  if (value.includes("youtube.com") || value === "youtu.be") return "YouTube";
  if (value.includes("instagram.com")) return "Instagram";
  if (value.includes("x.com") || value.includes("twitter.com")) return "X / Twitter";
  if (value.includes("reddit.com")) return "Reddit";
  if (value.includes("douyin.com")) return "抖音";
  if (value.includes("bilibili.com")) return "哔哩哔哩";
  if (value.includes("xiaohongshu.com")) return "小红书";
  if (value.includes("tiktok.com")) return "TikTok";
  return host || "当前页面";
}

async function saveSettingsPatch(patch) {
  const response = await sendMessage({ type: "updateSettings", patch });
  if (response?.ok && response.settings) {
    renderSettings(response.settings);
  }
}

async function refreshTasks() {
  const res = await sendMessage({ type: "getTasks", limit: 10 });
  if (res?.ok) {
    renderTasks(res.tasks || [], Number(res.activeCount || 0));
    if (res.appRunning) {
      connectionBadge.textContent = "运行中";
      connectionBadge.className = "badge badge-success";
    }
  }
}

async function refreshSniffedStreams() {
  if (typeof activeTabId !== "number") return;
  const res = await sendMessage({ type: "getSniffedStreams", tabId: activeTabId });
  if (res?.ok) {
    renderSniffedStreams(res.streams || []);
  }
}

async function init() {
  const [tabs, status] = await Promise.all([
    chrome.tabs.query({ active: true, currentWindow: true }),
    sendMessage({ type: "getStatus" }),
  ]);

  const tab = tabs?.[0];
  if (typeof tab?.id === "number") {
    activeTabId = tab.id;
  }
  if (tab?.url && /^https?:\/\//i.test(tab.url)) {
    activeTabUrl = tab.url;
    activeTabTitle = tab.title || "";
    try {
      activeHost = new URL(tab.url).hostname.toLowerCase();
    } catch {
      activeHost = "";
    }
    siteLabel.textContent = detectSiteChip(activeHost);
    tabTitle.textContent = tab.title || activeHost;
    tabUrl.textContent = tab.url;
    quickDownloadBtn.disabled = false;
    pickerBtn.disabled = false;
  } else {
    siteLabel.textContent = "不可解析";
    tabTitle.textContent = "当前标签页不是网页链接";
    tabUrl.textContent = tab?.url || "";
    quickDownloadBtn.disabled = true;
    pickerBtn.disabled = true;
  }

  if (status?.ok) {
    renderBridgeStatus(status.bridge);
    renderSettings(status.settings);
    renderCookieSync(status.cookieSync);
    renderTasks(status.tasks || [], Number(status.activeCount || 0));
  } else {
    renderBridgeStatus(null);
  }

  await refreshSniffedStreams();

  pollHandle = setInterval(() => {
    void refreshTasks();
    void refreshSniffedStreams();
  }, 1200);
}

window.addEventListener("unload", () => {
  if (pollHandle) clearInterval(pollHandle);
});

openAppBtn.addEventListener("click", () => {
  void sendMessage({ type: "taskAction", action: "showApp" });
});

quickDownloadBtn.addEventListener("click", async () => {
  if (!activeTabUrl) return;
  quickDownloadBtn.disabled = true;
  quickBtnLabel.textContent = "加入队列...";
  const result = await sendMessage({
    type: "quickDownload",
    url: activeTabUrl,
    title: activeTabTitle,
    source: "popup",
  });
  quickDownloadBtn.disabled = false;
  quickBtnLabel.textContent = "一键后台下载";

  if (result?.ok) {
    showFeedback(result.message || "已加入后台下载队列", "success");
    void refreshTasks();
  } else {
    showFeedback(result?.message || "发送失败，请检查桌面端连接", "error");
  }
});

pickerBtn.addEventListener("click", async () => {
  if (!activeTabUrl) return;
  pickerBtn.disabled = true;
  const result = await sendMessage({
    type: "openInSuperDownloader",
    url: activeTabUrl,
    source: "popup-picker",
  });
  pickerBtn.disabled = false;
  if (result?.ok) {
    showFeedback(result.message || "已在桌面端打开解析", "success");
  } else {
    showFeedback(result?.message || "打开失败，请检查桌面端连接", "error");
  }
});

toggleDownloadTakeover.addEventListener("change", () => {
  void saveSettingsPatch({ downloadTakeover: toggleDownloadTakeover.checked });
});

takeoverMinSizeSelect.addEventListener("change", () => {
  void saveSettingsPatch({ takeoverMinSizeMb: Number(takeoverMinSizeSelect.value) });
});

toggleStreamSniffing.addEventListener("change", () => {
  void saveSettingsPatch({ streamSniffing: toggleStreamSniffing.checked });
});

clearSniffedBtn.addEventListener("click", async () => {
  if (typeof activeTabId !== "number") return;
  await sendMessage({ type: "clearSniffedStreams", tabId: activeTabId });
  renderSniffedStreams([]);
});

toggleQuickMode.addEventListener("change", () => {
  void saveSettingsPatch({ clickMode: toggleQuickMode.checked ? "quick" : "picker" });
});

toggleEnabled.addEventListener("change", () => {
  void saveSettingsPatch({ enabled: toggleEnabled.checked });
});

toggleFallback.addEventListener("change", () => {
  void saveSettingsPatch({ fallbackEnabled: toggleFallback.checked });
});

toggleCurrentSite.addEventListener("change", () => {
  if (!activeHost) return;
  const set = new Set(currentSettings.disabledHosts);
  if (toggleCurrentSite.checked) {
    set.delete(activeHost);
  } else {
    set.add(activeHost);
  }
  void saveSettingsPatch({ disabledHosts: Array.from(set) });
});

syncNowBtn.addEventListener("click", async () => {
  syncNowBtn.disabled = true;
  syncNowBtn.textContent = "同步中...";
  const response = await sendMessage({ type: "syncCookiesNow" });
  syncNowBtn.disabled = false;
  syncNowBtn.textContent = "立即同步";
  if (response?.ok) {
    renderCookieSync(response.cookieSync);
    showFeedback("已刷新受限网站登录会话", "success");
  }
});

const scanBatchBtn = document.getElementById("scanBatchBtn");
const batchCard = document.getElementById("batchCard");
const batchCountLabel = document.getElementById("batchCountLabel");
const batchSendBtn = document.getElementById("batchSendBtn");
const batchList = document.getElementById("batchList");
let collectedBatchItems = [];

function renderBatchCollector(items) {
  collectedBatchItems = items;
  if (!batchCard || !batchList || !batchCountLabel) return;
  batchCard.hidden = items.length === 0;
  batchCountLabel.textContent = `${items.length} 项`;
  batchList.textContent = "";
  for (const item of items.slice(0, 30)) {
    const row = document.createElement("div");
    row.className = "sniffed-item";
    const label = document.createElement("span");
    label.className = "sniffed-url";
    const kindTag = item.kind === "video" ? "[视频]" : item.kind === "image" ? "[原图]" : `[${item.platform || "帖子"}]`;
    label.textContent = `${kindTag} ${item.title || item.url}`;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "link-btn";
    btn.textContent = "下载";
    btn.addEventListener("click", async () => {
      btn.disabled = true;
      btn.textContent = "已推送";
      await sendMessage({
        type: "quickDownload",
        url: item.url,
        title: item.title || "",
        referer: activeTabUrl,
      });
    });
    row.appendChild(label);
    row.appendChild(btn);
    batchList.appendChild(row);
  }
}

if (scanBatchBtn) {
  scanBatchBtn.addEventListener("click", async () => {
    if (activeTabId == null) return;
    scanBatchBtn.disabled = true;
    scanBatchBtn.textContent = "扫描中...";
    try {
      const res = await new Promise((resolve) => {
        chrome.tabs.sendMessage(activeTabId, { type: "collectPageMedia" }, (resp) => {
          if (chrome.runtime.lastError) {
            resolve({ ok: false, error: chrome.runtime.lastError.message });
            return;
          }
          resolve(resp || { ok: false });
        });
      });
      if (res?.ok && Array.isArray(res.items) && res.items.length > 0) {
        renderBatchCollector(res.items);
        showFeedback(`已扫描到 ${res.items.length} 个可采集媒体/帖子链接`, "success");
      } else {
        renderBatchCollector([]);
        showFeedback("当前页面未发现可批量采集的高清图片、视频或帖子链接", "error");
      }
    } finally {
      scanBatchBtn.disabled = false;
      scanBatchBtn.textContent = "批量采集";
    }
  });
}

if (batchSendBtn) {
  batchSendBtn.addEventListener("click", async () => {
    if (collectedBatchItems.length === 0) return;
    batchSendBtn.disabled = true;
    let pushed = 0;
    for (const item of collectedBatchItems.slice(0, 30)) {
      const resp = await sendMessage({
        type: "quickDownload",
        url: item.url,
        title: item.title || "",
        referer: activeTabUrl,
      });
      if (resp?.ok) pushed += 1;
    }
    batchSendBtn.disabled = false;
    showFeedback(`已批量推送 ${pushed} 个项目至桌面端下载队列`, "success");
  });
}

void init();
