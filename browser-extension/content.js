(function initSuperDownloaderContent() {
  "use strict";

  const Adapters = globalThis.SuperDownloaderAdapters;
  if (!Adapters) return;

  const SVG_NS = "http://www.w3.org/2000/svg";
  const SETTINGS_STORAGE_KEY = "sd_extension_settings";
  const TWITTER_DOWNLOADED_STORAGE_KEY = "sd_twitter_downloaded_posts";
  const DOWNLOADED_MEDIA_STORAGE_KEY = "sd_downloaded_media_keys";
  const BUTTON_HOST_ATTR = "data-sd-button-host";
  const TWITTER_POST_ID_ATTR = "data-sd-twitter-post-id";
  const FLOATING_HOST_ID = "sd-ext-floating-host";
  const TOAST_HOST_ID = "sd-ext-toast-host";

  function createSvgIcon(kind) {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("fill", "none");
    svg.setAttribute("stroke", "currentColor");
    svg.setAttribute("stroke-linecap", "round");
    svg.setAttribute("stroke-linejoin", "round");
    svg.setAttribute("aria-hidden", "true");

    const add = (tag, attrs) => {
      const el = document.createElementNS(SVG_NS, tag);
      for (const [key, value] of Object.entries(attrs)) {
        el.setAttribute(key, value);
      }
      svg.appendChild(el);
    };

    if (kind === "twitter-loading") {
      svg.setAttribute("class", "sd-icon sd-spin");
      svg.setAttribute("stroke", "#1d9bf0");
      add("circle", { cx: "12", cy: "12", r: "9", "stroke-width": "2.6", opacity: "0.28" });
      add("path", { d: "M12 3a9 9 0 0 1 9 9", "stroke-width": "2.6" });
    } else if (kind === "twitter-completed") {
      svg.setAttribute("class", "sd-icon");
      svg.setAttribute("stroke", "#1d9bf0");
      svg.setAttribute("stroke-width", "2.1");
      add("path", { d: "M21 15v3.5a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 18.5V15" });
      add("polyline", { points: "7.5 10.5 11 14 18.5 5.5", "stroke-width": "2.3" });
    } else if (kind === "twitter-failed") {
      svg.setAttribute("class", "sd-icon");
      svg.setAttribute("stroke", "#f4212e");
      svg.setAttribute("stroke-width", "2.1");
      add("circle", { cx: "12", cy: "12", r: "9.5" });
      add("line", { x1: "12", y1: "7.5", x2: "12", y2: "13" });
      add("circle", { cx: "12", cy: "16.5", r: "0.9", fill: "#f4212e", stroke: "none" });
    } else if (kind === "twitter-idle") {
      svg.setAttribute("class", "sd-icon");
      svg.setAttribute("stroke-width", "1.95");
      add("path", { d: "M21 15v3.5a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 18.5V15" });
      add("polyline", { points: "7.5 10 12 14.5 16.5 10" });
      add("line", { x1: "12", y1: "14.5", x2: "12", y2: "3.5" });
    } else if (kind === "solid-idle") {
      svg.setAttribute("viewBox", "0 0 28 28");
      svg.setAttribute("class", "sd-icon");
      svg.setAttribute("fill", "currentColor");
      svg.setAttribute("stroke", "none");
      add("path", {
        d: "M14 18.8c-.45 0-.88-.19-1.18-.53l-4.7-5.3c-.68-.77-.13-1.97.9-1.97H12V5.2c0-1.1.9-2 2-2s2 .9 2 2V11h2.98c1.03 0 1.58 1.2.9 1.97l-4.7 5.3c-.3.34-.73.53-1.18.53Z",
      });
      add("path", {
        d: "M23.1 16.5c.94 0 1.7.76 1.7 1.7v3.3c0 1.93-1.57 3.5-3.5 3.5H6.7c-1.93 0-3.5-1.57-3.5-3.5v-3.3c0-.94.76-1.7 1.7-1.7s1.7.76 1.7 1.7v2.4c0 .55.45 1 1 1h12.8c.55 0 1-.45 1-1v-2.4c0-.94.76-1.7 1.7-1.7Z",
      });
    } else if (kind === "youtube-idle") {
      svg.setAttribute("class", "sd-icon sd-yt-icon");
      svg.setAttribute("data-sd-icon", "youtube-double-chevron");
      svg.setAttribute("stroke-width", "2.1");
      add("path", { d: "M7.75 5.25 12 9.5l4.25-4.25", opacity: "0.62" });
      add("path", { d: "M7.25 10.75 12 15.5l4.75-4.75" });
      add("path", { d: "M6 19.25h12" });
    } else if (kind === "loading") {
      svg.setAttribute("class", "sd-icon sd-spin");
      add("circle", { cx: "12", cy: "12", r: "8.5", "stroke-width": "2.2", opacity: "0.22" });
      add("path", { d: "M12 3.5a8.5 8.5 0 0 1 8.5 8.5", "stroke-width": "2.2" });
    } else if (kind === "success") {
      svg.setAttribute("class", "sd-icon");
      svg.setAttribute("stroke-width", "2.2");
      add("path", { d: "M5 12.5 9.5 17 19 7.5" });
    } else if (kind === "close") {
      svg.setAttribute("stroke-width", "2");
      add("line", { x1: "6.5", y1: "6.5", x2: "17.5", y2: "17.5" });
      add("line", { x1: "17.5", y1: "6.5", x2: "6.5", y2: "17.5" });
    } else {
      svg.setAttribute("class", "sd-icon sd-dl-icon");
      svg.setAttribute("stroke-width", "1.85");
      add("path", { d: "M20 15.5v2.75A2.75 2.75 0 0 1 17.25 21H6.75A2.75 2.75 0 0 1 4 18.25V15.5" });
      add("path", { d: "M12 3.75v10.75" });
      add("path", { d: "M7.5 10.5 12 15l4.5-4.5" });
    }

    return svg;
  }

  const INLINE_STYLES = `
    :host {
      display: inline-flex;
      align-items: center;
      vertical-align: middle;
      flex-shrink: 0;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      -webkit-font-smoothing: antialiased;
    }
    button {
      all: unset;
      box-sizing: border-box;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      cursor: pointer;
      user-select: none;
      white-space: nowrap;
      line-height: 1;
      transition: background-color 150ms ease, color 150ms ease, border-color 150ms ease, transform 120ms cubic-bezier(0.22, 1, 0.36, 1), opacity 150ms ease;
    }
    button:active { transform: scale(0.96); }
    button:focus-visible { outline: 2px solid currentColor; outline-offset: 2px; }
    button:disabled { opacity: 0.72; cursor: wait; }
    .sd-icon { width: 18px; height: 18px; flex-shrink: 0; display: block; }
    .sd-dl-icon { stroke-width: var(--sd-icon-stroke, 1.85); }
    .sd-spin { animation: sd-spin 0.8s linear infinite; }
    @keyframes sd-spin { to { transform: rotate(360deg); } }

    /* YouTube watch bar button — matches native circle or tonal pill dynamically */
    :host([data-sd-button-host="youtube"]) {
      height: var(--sd-yt-height, 36px);
      align-items: flex-start;
      align-self: var(--sd-yt-align-self, flex-start);
    }
    .v-youtube {
      height: var(--sd-yt-height, 36px);
      margin-left: var(--sd-yt-gap, 8px);
      padding: 0 16px 0 12px;
      border-radius: var(--sd-yt-radius, 18px);
      font-family: var(--sd-yt-font, "Roboto", "Arial", -apple-system, BlinkMacSystemFont, sans-serif);
      font-size: 14px;
      font-weight: 500;
      letter-spacing: 0;
      gap: 6px;
      background: var(--sd-yt-bg, rgba(0, 0, 0, 0.05));
      color: var(--sd-yt-color, #0f0f0f);
    }
    .v-youtube.is-icon-only {
      width: var(--sd-yt-height, 36px);
      padding: 0;
      border-radius: 9999px;
      gap: 0;
    }
    .v-youtube.is-icon-only .sd-label { display: none; }
    .v-youtube:hover { background: var(--sd-yt-hover-bg, rgba(196, 90, 54, 0.14)); }
    .v-youtube.dark {
      background: var(--sd-yt-bg, rgba(255, 255, 255, 0.1));
      color: var(--sd-yt-color, #f1f1f1);
    }
    .v-youtube.dark:hover { background: var(--sd-yt-hover-bg, rgba(223, 125, 91, 0.22)); }
    .v-youtube .sd-icon { width: 21px; height: 21px; color: #c45a36; }
    .v-youtube.dark .sd-icon { color: #df7d5b; }
    .v-youtube.is-success .sd-icon { color: inherit; }

    /* YouTube Shorts circular rail button — matches native reel-action-bar-view-model rhythm */
    .v-youtube-shorts {
      width: var(--sd-yts-size, 48px);
      flex-direction: column;
      gap: 4px;
      color: var(--sd-yts-label-color, #0f0f0f);
      font-family: "Roboto", "Arial", -apple-system, BlinkMacSystemFont, sans-serif;
      font-size: 13px;
      line-height: 18px;
      font-weight: 500;
      text-align: center;
      text-shadow: var(--sd-yts-shadow, none);
    }
    .v-youtube-shorts .sd-circle {
      width: var(--sd-yts-size, 48px);
      height: var(--sd-yts-size, 48px);
      border-radius: 9999px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      color: var(--sd-yts-color, #0f0f0f);
      background: var(--sd-yts-bg, rgba(0, 0, 0, 0.05));
      backdrop-filter: var(--sd-yts-blur, none);
      -webkit-backdrop-filter: var(--sd-yts-blur, none);
      transition: background-color 150ms ease, transform 140ms ease;
    }
    .v-youtube-shorts:hover .sd-circle {
      background: var(--sd-yts-hover-bg, rgba(0, 0, 0, 0.1));
    }
    .v-youtube-shorts.dark { color: var(--sd-yts-label-color, #f1f1f1); }
    .v-youtube-shorts.dark .sd-circle {
      color: var(--sd-yts-color, #f1f1f1);
      background: var(--sd-yts-bg, rgba(255, 255, 255, 0.1));
    }
    .v-youtube-shorts.dark:hover .sd-circle {
      background: var(--sd-yts-hover-bg, rgba(255, 255, 255, 0.2));
    }
    .v-youtube-shorts .sd-icon { width: 24px; height: 24px; }

    /* Instagram action icon — matches native 40x40 outline icon buttons */
    .v-instagram {
      width: var(--sd-ig-size, 40px);
      height: var(--sd-ig-size, 40px);
      margin-right: var(--sd-ig-mr, 4px);
      border-radius: 9999px;
      color: var(--sd-ig-color, #262626);
    }
    .v-instagram:hover { opacity: 0.55; }
    .v-instagram.dark { color: var(--sd-ig-color, #f5f5f5); }
    .v-instagram.dark:hover { opacity: 0.65; }
    .v-instagram .sd-icon { width: 24px; height: 24px; --sd-icon-stroke: 1.9; }

    /* X / Twitter tweet action icon.
       The native action row is only ~20px tall and may use align-items: stretch, so the
       host takes no vertical space; otherwise the 36px hit area stretches the row and
       pushes every icon except Grok down. */
    :host([data-sd-button-host="twitter"]) {
      height: 0;
      align-self: center;
      overflow: visible;
    }
    .v-twitter {
      width: var(--sd-x-btn-size, 36px);
      height: var(--sd-x-btn-size, 36px);
      flex-shrink: 0;
      border-radius: 9999px;
      color: var(--sd-x-color, rgb(83, 100, 113));
    }
    .v-twitter:hover {
      color: rgb(29, 155, 240);
      background: rgba(29, 155, 240, 0.1);
    }
    .v-twitter:active {
      background: rgba(29, 155, 240, 0.2);
    }
    .v-twitter.dark {
      color: var(--sd-x-color, rgb(113, 118, 123));
    }
    .v-twitter.dark:hover {
      color: rgb(29, 155, 240);
      background: rgba(29, 155, 240, 0.12);
    }
    .v-twitter.dark:active {
      background: rgba(29, 155, 240, 0.22);
    }
    .v-twitter.is-completed {
      color: rgb(29, 155, 240);
    }
    .v-twitter.is-completed:hover {
      color: rgb(29, 155, 240);
      background: rgba(29, 155, 240, 0.12);
    }
    .v-twitter.is-failed {
      color: rgb(244, 33, 46);
    }
    .v-twitter .sd-icon {
      width: var(--sd-x-icon-size, 18.75px);
      height: var(--sd-x-icon-size, 18.75px);
    }

    /* Reddit pill button — matches Shreddit 32px action pills */
    .v-reddit {
      height: var(--sd-reddit-height, 32px);
      margin-left: var(--sd-reddit-gap, 8px);
      padding: 0 12px;
      border-radius: var(--sd-reddit-radius, 9999px);
      font-size: 12px;
      font-weight: 600;
      gap: 6px;
      background: var(--sd-reddit-bg, #eaedef);
      color: var(--sd-reddit-color, #0f1a1c);
    }
    .v-reddit:hover { background: #dce1e5; }
    .v-reddit.dark {
      background: var(--sd-reddit-bg, rgba(255, 255, 255, 0.08));
      color: var(--sd-reddit-color, #eef1f3);
    }
    .v-reddit.dark:hover { background: rgba(255, 255, 255, 0.16); }
    .v-reddit .sd-icon { width: 16px; height: 16px; --sd-icon-stroke: 1.9; }

    /* Douyin right rail button — matches native solid shadowed rail icons */
    .v-douyin {
      flex-direction: column;
      gap: 2px;
      margin: 8px 0;
      color: rgba(255, 255, 255, 0.92);
      font-size: 13px;
      line-height: 18px;
      font-weight: 500;
      text-shadow: 0 1px 2px rgba(0, 0, 0, 0.42);
    }
    .v-douyin .sd-circle {
      width: 38px;
      height: 38px;
      border-radius: 9999px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      background: transparent;
      transition: transform 150ms ease;
    }
    .v-douyin:hover { color: #ffffff; }
    .v-douyin:hover .sd-circle { transform: scale(1.08); }
    .v-douyin .sd-icon {
      width: 30px;
      height: 30px;
      filter: drop-shadow(0 1px 3px rgba(0, 0, 0, 0.45));
    }

    /* Bilibili toolbar item — matches native 28px solid filled icon + label */
    .v-bilibili {
      height: 36px;
      padding: 0;
      margin-left: var(--sd-bili-gap, 0px);
      gap: 8px;
      font-family: var(--sd-bili-font, inherit);
      font-size: var(--sd-bili-font-size, 13px);
      font-weight: var(--sd-bili-font-weight, 400);
      line-height: 18px;
      color: var(--sd-bili-color, #61666d);
      background: transparent;
    }
    .v-bilibili:hover { color: #00aeec; }
    .v-bilibili.dark {
      color: var(--sd-bili-color, #a2a7ae);
      background: transparent;
    }
    .v-bilibili.dark:hover { color: #3dc5f5; }
    .v-bilibili .sd-icon {
      width: var(--sd-bili-icon-size, 28px);
      height: var(--sd-bili-icon-size, 28px);
    }

    /* Xiaohongshu interaction bar item — matches minimalist monochrome outline icons */
    .v-xiaohongshu {
      height: 32px;
      padding: 0;
      margin-left: var(--sd-xhs-gap, 10px);
      gap: 4px;
      font-size: 14px;
      font-weight: 400;
      color: var(--sd-xhs-color, rgba(51, 51, 51, 0.8));
      background: transparent;
    }
    .v-xiaohongshu:hover { color: #ff2442; }
    .v-xiaohongshu.dark {
      color: var(--sd-xhs-color, rgba(255, 255, 255, 0.82));
      background: transparent;
    }
    .v-xiaohongshu.dark:hover { color: #ff5c72; }
    .v-xiaohongshu .sd-icon { width: 20px; height: 20px; --sd-icon-stroke: 1.8; }

    /* Status accents */
    button.is-success {
      color: #059669 !important;
    }
    button.dark.is-success, .v-douyin.is-success {
      color: #34d399 !important;
    }
    .v-youtube-shorts.is-success .sd-circle {
      color: #059669 !important;
    }
    .v-youtube-shorts.dark.is-success .sd-circle {
      color: #34d399 !important;
    }
  `;

  const TOAST_STYLES = `
    .toast {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      display: inline-flex;
      align-items: center;
      gap: 8px;
      max-width: 340px;
      padding: 10px 15px;
      border-radius: 12px;
      font-size: 13px;
      line-height: 1.4;
      font-weight: 500;
      color: #f8fafc;
      background: rgba(20, 22, 27, 0.9);
      backdrop-filter: blur(14px);
      -webkit-backdrop-filter: blur(14px);
      box-shadow: 0 10px 30px rgba(0, 0, 0, 0.24), 0 1px 3px rgba(0, 0, 0, 0.12);
      border: 1px solid rgba(255, 255, 255, 0.1);
      opacity: 0;
      transform: translateY(8px) scale(0.98);
      transition: opacity 180ms ease, transform 180ms cubic-bezier(0.22, 1, 0.36, 1);
    }
    .toast::before {
      content: "";
      width: 7px;
      height: 7px;
      border-radius: 9999px;
      flex-shrink: 0;
      background: #34d399;
    }
    .toast.visible { opacity: 1; transform: translateY(0) scale(1); }
    .toast.error {
      background: rgba(153, 27, 27, 0.92);
      border-color: rgba(254, 202, 202, 0.2);
    }
    .toast.error::before { background: #fca5a5; }
  `;

  const FLOATING_STYLES = `
    .sd-fab-wrap {
      display: inline-flex;
      align-items: center;
      height: 36px;
      padding: 3px;
      gap: 2px;
      border-radius: 9999px;
      background: rgba(255, 255, 255, 0.9);
      color: #0f172a;
      box-shadow: 0 6px 20px rgba(15, 23, 42, 0.12), 0 1px 3px rgba(15, 23, 42, 0.06);
      border: 1px solid rgba(15, 23, 42, 0.09);
      backdrop-filter: blur(14px);
      -webkit-backdrop-filter: blur(14px);
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      -webkit-font-smoothing: antialiased;
      transition: transform 160ms cubic-bezier(0.22, 1, 0.36, 1), box-shadow 160ms ease, background-color 160ms ease;
    }
    .sd-fab-wrap:hover {
      transform: translateY(-1px);
      box-shadow: 0 10px 26px rgba(15, 23, 42, 0.16), 0 2px 6px rgba(15, 23, 42, 0.08);
    }
    .sd-fab-wrap.dark {
      background: rgba(22, 24, 29, 0.88);
      color: #f8fafc;
      border-color: rgba(255, 255, 255, 0.12);
      box-shadow: 0 8px 24px rgba(0, 0, 0, 0.36), 0 1px 3px rgba(0, 0, 0, 0.2);
    }
    .sd-fab-wrap.dark:hover {
      box-shadow: 0 12px 30px rgba(0, 0, 0, 0.44);
    }
    button {
      all: unset;
      box-sizing: border-box;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      user-select: none;
      line-height: 1;
      transition: background-color 140ms ease, color 140ms ease, transform 120ms ease;
    }
    button:active { transform: scale(0.95); }
    .sd-fab-main {
      height: 30px;
      gap: 6px;
      padding: 0 12px 0 10px;
      border-radius: 9999px;
      font-size: 13px;
      font-weight: 500;
      color: inherit;
    }
    .sd-fab-main:hover { background: rgba(15, 23, 42, 0.07); }
    .sd-fab-wrap.dark .sd-fab-main:hover { background: rgba(255, 255, 255, 0.1); }
    .sd-fab-main:disabled { opacity: 0.7; cursor: wait; }
    .sd-fab-main.is-success { color: #059669; }
    .sd-fab-wrap.dark .sd-fab-main.is-success { color: #34d399; }
    .sd-fab-close {
      width: 26px;
      height: 26px;
      border-radius: 9999px;
      color: rgba(15, 23, 42, 0.45);
    }
    .sd-fab-close:hover {
      color: #0f172a;
      background: rgba(15, 23, 42, 0.08);
    }
    .sd-fab-wrap.dark .sd-fab-close { color: rgba(248, 250, 252, 0.5); }
    .sd-fab-wrap.dark .sd-fab-close:hover {
      color: #ffffff;
      background: rgba(255, 255, 255, 0.12);
    }
    .sd-fab-close svg { width: 12px; height: 12px; display: block; }
    .sd-icon { width: 16px; height: 16px; flex-shrink: 0; display: block; }
    .sd-dl-icon { stroke-width: 1.9; }
    .sd-spin { animation: sd-spin 0.8s linear infinite; }
    @keyframes sd-spin { to { transform: rotate(360deg); } }
  `;

  let settings = {
    enabled: true,
    fallbackEnabled: true,
    clickMode: "quick",
    disabledHosts: [],
  };
  let downloadedTwitterPostIds = new Set();
  let downloadedMediaKeys = new Set();
  let floatingDismissedForSession = false;
  let lastHref = location.href;
  let scanTimer = null;
  let toastTimer = null;

  function currentHost() {
    return (location.hostname || "").toLowerCase();
  }

  function isEnabledOnCurrentPage() {
    if (!settings.enabled) return false;
    const host = currentHost();
    return !settings.disabledHosts.includes(host);
  }

  function isDarkPage() {
    const html = document.documentElement;
    if (
      html.hasAttribute("dark") ||
      html.getAttribute("data-theme") === "dark" ||
      html.classList.contains("theme-dark") ||
      html.classList.contains("dark")
    ) {
      return true;
    }
    try {
      const bg = getComputedStyle(document.body || html).backgroundColor;
      const match = bg && bg.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
      if (match) {
        const [r, g, b] = [Number(match[1]), Number(match[2]), Number(match[3])];
        if (r + g + b > 0 || bg.startsWith("rgb(")) {
          const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
          return luminance < 120;
        }
      }
    } catch {
      // Fallback to media query below.
    }
    return window.matchMedia?.("(prefers-color-scheme: dark)")?.matches || false;
  }

  function dispatchDownload(url, { source, title, forcePicker = false, directMedia } = {}) {
    const usePicker = forcePicker || settings.clickMode === "picker";
    const payload = usePicker
      ? { type: "openInSuperDownloader", url, source }
      : {
          type: "quickDownload",
          url,
          title: title || document.title || "",
          source,
          ...(Array.isArray(directMedia) && directMedia.length > 0 ? { directMedia } : {}),
        };
    return new Promise((resolve) => {
      try {
        chrome.runtime.sendMessage(payload, (response) => {
          if (chrome.runtime.lastError) {
            resolve({
              ok: false,
              message: "扩展已更新，请刷新当前页面后再试",
            });
            return;
          }
          resolve(response || { ok: false, message: "未收到扩展响应" });
        });
      } catch {
        resolve({ ok: false, message: "扩展上下文已失效，请刷新页面" });
      }
    });
  }

  function showToast(message, isError = false) {
    let host = document.getElementById(TOAST_HOST_ID);
    if (!host) {
      host = document.createElement("div");
      host.id = TOAST_HOST_ID;
      host.style.cssText =
        "position:fixed;right:20px;bottom:76px;z-index:2147483647;pointer-events:none;";
      const shadow = host.attachShadow({ mode: "open" });
      const style = document.createElement("style");
      style.textContent = TOAST_STYLES;
      const box = document.createElement("div");
      box.className = "toast";
      box.setAttribute("role", "status");
      box.setAttribute("aria-live", "polite");
      shadow.append(style, box);
      (document.body || document.documentElement).appendChild(host);
    }

    const box = host.shadowRoot?.querySelector(".toast");
    if (!box) return;
    box.textContent = message;
    box.classList.toggle("error", Boolean(isError));
    box.classList.add("visible");

    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      box.classList.remove("visible");
    }, isError ? 4200 : 2400);
  }

  function getMediaKey(url) {
    if (!url || typeof Adapters.getDownloadedMediaKey !== "function") return null;
    return Adapters.getDownloadedMediaKey(url);
  }

  function isMediaDownloaded(url) {
    const key = getMediaKey(url);
    return Boolean(key && downloadedMediaKeys.has(key));
  }

  function syncInlineButtonStates() {
    document.querySelectorAll(`[${BUTTON_HOST_ATTR}]`).forEach((host) => {
      if (typeof host.__sdSyncState === "function") {
        host.__sdSyncState();
      }
    });
    if (Adapters.detectSite(location.href) === "reddit") {
      document.querySelectorAll("shreddit-post").forEach((post) => {
        post.shadowRoot?.querySelectorAll(`[${BUTTON_HOST_ATTR}]`).forEach((host) => {
          if (typeof host.__sdSyncState === "function") {
            host.__sdSyncState();
          }
        });
      });
    }
    const floatingHost = document.getElementById(FLOATING_HOST_ID);
    if (typeof floatingHost?.__sdSyncState === "function") {
      floatingHost.__sdSyncState();
    }
  }

  function createInlineButton({
    variant,
    source,
    label = "",
    title = "一键后台下载（按住 Option/Alt 点击可选画质）",
    circular = false,
    iconStyle = null,
    resolveUrl,
    resolveTitle,
    dark = isDarkPage(),
  }) {
    const host = document.createElement("span");
    host.setAttribute(BUTTON_HOST_ATTR, variant);
    const shadow = host.attachShadow({ mode: "open" });

    const style = document.createElement("style");
    style.textContent = INLINE_STYLES;

    const btn = document.createElement("button");
    btn.type = "button";
    btn.title = title;
    btn.setAttribute("aria-label", title);
    btn.className = `v-${variant}${dark ? " dark" : ""}`;

    const safeResolveUrl = () => {
      try {
        return typeof resolveUrl === "function" ? resolveUrl() : null;
      } catch {
        return null;
      }
    };

    const titleForState = (state) => {
      if (state === "loading") return "正在加入 SuperDownloader 下载队列...";
      if (state === "success" || state === "completed") {
        return "已下载（点击重新下载，按住 Option/Alt 可选画质）";
      }
      return title;
    };

    let currentState = isMediaDownloaded(safeResolveUrl()) ? "completed" : "idle";
    let successResetTimer = null;

    const setVisual = (state) => {
      currentState = state;
      const iconKind =
        state === "loading"
          ? "loading"
          : state === "success" || state === "completed"
            ? "success"
            : iconStyle
              ? `${iconStyle}-idle`
              : "idle";
      const iconNode = createSvgIcon(iconKind);
      const text =
        state === "loading"
          ? label ? "下载中..." : ""
          : state === "success"
            ? label ? "已加入" : ""
            : state === "completed"
              ? label ? "已下载" : ""
              : label;
      btn.classList.toggle("is-success", state === "success" || state === "completed");
      btn.classList.toggle("is-completed", state === "completed");
      btn.setAttribute("data-sd-state", state);
      btn.disabled = state === "loading";
      const nextTitle = titleForState(state);
      btn.title = nextTitle;
      btn.setAttribute("aria-label", nextTitle);

      const children = [];
      if (circular) {
        const circle = document.createElement("span");
        circle.className = "sd-circle";
        circle.appendChild(iconNode);
        children.push(circle);
      } else {
        children.push(iconNode);
      }
      if (text) {
        const textSpan = document.createElement("span");
        textSpan.className = "sd-label";
        textSpan.textContent = text;
        children.push(textSpan);
      }
      btn.replaceChildren(...children);
    };

    host.__sdSyncState = () => {
      if (currentState === "loading" || currentState === "success") return;
      const desired = isMediaDownloaded(safeResolveUrl()) ? "completed" : "idle";
      if (currentState !== desired) {
        setVisual(desired);
      }
    };

    setVisual(currentState);

    const stopCardNavigation = (event) => {
      event.stopPropagation();
    };
    btn.addEventListener("pointerdown", stopCardNavigation);
    btn.addEventListener("mousedown", stopCardNavigation);

    btn.addEventListener("click", async (event) => {
      event.preventDefault();
      event.stopPropagation();
      if (currentState === "loading") return;
      const targetUrl = safeResolveUrl();
      if (!targetUrl) {
        showToast("未识别到可解析的媒体链接", true);
        return;
      }
      if (successResetTimer) {
        clearTimeout(successResetTimer);
        successResetTimer = null;
      }
      const mediaKey = getMediaKey(targetUrl);
      const wasDownloaded = Boolean(mediaKey && downloadedMediaKeys.has(mediaKey));
      const titleHint = typeof resolveTitle === "function" ? resolveTitle() : document.title;
      setVisual("loading");
      const result = await dispatchDownload(targetUrl, {
        source,
        title: titleHint,
        forcePicker: Boolean(event.altKey),
      });
      if (result.ok) {
        if (mediaKey) {
          downloadedMediaKeys.add(mediaKey);
        }
        setVisual("success");
        syncInlineButtonStates();
        showToast(
          wasDownloaded
            ? `重新下载：${result.message || "已加入后台下载队列"}`
            : result.message || "已加入后台下载队列"
        );
        successResetTimer = setTimeout(() => {
          successResetTimer = null;
          setVisual(isMediaDownloaded(safeResolveUrl()) ? "completed" : "idle");
        }, 1800);
      } else {
        setVisual(isMediaDownloaded(safeResolveUrl()) ? "completed" : "idle");
        showToast(result.message || "发送失败，请检查桌面端连接", true);
      }
    });

    shadow.append(style, btn);
    return host;
  }

  function hasHostInside(container, variant) {
    return Boolean(container.querySelector(`[${BUTTON_HOST_ATTR}="${variant}"]`));
  }

  function isVisibleElement(el) {
    if (!el || el.isConnected === false) return false;
    if (el.hidden || el.getAttribute?.("aria-hidden") === "true") return false;
    try {
      const style = getComputedStyle(el);
      if (style.display === "none" || style.visibility === "hidden" || style.opacity === "0") {
        return false;
      }
      const rect = el.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0;
    } catch {
      return false;
    }
  }

  function pickMostVisibleElement(elements) {
    let best = null;
    let bestScore = -1;
    const vh = window.innerHeight || document.documentElement?.clientHeight || 900;
    const vw = window.innerWidth || document.documentElement?.clientWidth || 1280;

    for (const el of elements) {
      if (!isVisibleElement(el)) continue;
      let score = 0;
      try {
        const rect = el.getBoundingClientRect();
        const visibleH = Math.max(0, Math.min(rect.bottom, vh) - Math.max(rect.top, 0));
        const visibleW = Math.max(0, Math.min(rect.right, vw) - Math.max(rect.left, 0));
        if (visibleH > 0 && visibleW > 0) {
          const centerY = (rect.top + rect.bottom) / 2;
          score = visibleH * visibleW + Math.max(0, vh - Math.abs(centerY - vh / 2));
        }
      } catch {
        score = 0;
      }
      if (score > bestScore) {
        bestScore = score;
        best = el;
      }
    }
    return best;
  }

  function isInsideShortsCommentPanel(el) {
    return Boolean(
      el?.closest?.(
        "#shorts-panel-container, ytd-engagement-panel-section-list-renderer, ytd-comment-thread-renderer"
      )
    );
  }

  function findYouTubeShortsActionRail() {
    const shortsRoot =
      pickMostVisibleElement(Array.from(document.querySelectorAll("ytd-shorts"))) || document;
    const activeReel = document.querySelector("ytd-reel-video-renderer[is-active]");

    // 1. Prefer modern view-model action bar (works even when ytd-reel-video-renderer
    //    lacks [is-active] or when YouTube renders the action bar outside it).
    if (activeReel) {
      const activeViewModel = pickMostVisibleElement(
        Array.from(activeReel.querySelectorAll("reel-action-bar-view-model"))
      );
      if (activeViewModel) return activeViewModel;
    }

    let viewModelBars = Array.from(shortsRoot.querySelectorAll("reel-action-bar-view-model"));
    if (viewModelBars.length === 0) {
      viewModelBars = queryElementsDeep(shortsRoot, "reel-action-bar-view-model");
    }
    const visibleViewModel = pickMostVisibleElement(
      viewModelBars.filter((el) => !isInsideShortsCommentPanel(el))
    );
    if (visibleViewModel) return visibleViewModel;

    // 2. Resilient fallback if YouTube renames reel-action-bar-view-model:
    //    locate the visible Shorts like button and use its vertical column parent.
    const likeButtons = Array.from(
      shortsRoot.querySelectorAll("like-button-view-model, ytd-toggle-button-renderer#like-button")
    ).filter((el) => !isInsideShortsCommentPanel(el));
    const likeParents = [];
    for (const likeEl of likeButtons) {
      const parent = likeEl.parentElement;
      if (!parent || parent.children.length < 2 || likeParents.includes(parent)) continue;
      if (isInsideShortsCommentPanel(parent)) continue;
      try {
        const rect = parent.getBoundingClientRect();
        if (rect.width > 0 && rect.width <= 120) {
          likeParents.push(parent);
        }
      } catch {
        likeParents.push(parent);
      }
    }
    const visibleLikeRail = pickMostVisibleElement(likeParents);
    if (visibleLikeRail) return visibleLikeRail;

    // 3. Legacy Shorts #actions inside an active or visible reel renderer.
    if (activeReel) {
      const activeLegacyRail = pickMostVisibleElement(
        Array.from(activeReel.querySelectorAll("#actions"))
      );
      if (activeLegacyRail) return activeLegacyRail;
    }

    const legacyRails = Array.from(
      shortsRoot.querySelectorAll(
        "ytd-reel-video-renderer #actions, ytd-reel-player-overlay-renderer #actions"
      )
    );
    const visibleLegacyRail = pickMostVisibleElement(legacyRails);
    if (visibleLegacyRail) return visibleLegacyRail;

    // 4. Outer actions container fallback inside ytd-shorts.
    const outerContainers = Array.from(
      shortsRoot.querySelectorAll(
        ".ytReelPlayerOverlayViewModelActionsContainer, .ytwReelsPlayerOverlayLayoutViewModelHostActionBar"
      )
    );
    return pickMostVisibleElement(outerContainers);
  }

  function isShortsRailDark(rail) {
    try {
      const nativeBtn = rail.querySelector("button");
      if (nativeBtn) {
        const color = getComputedStyle(nativeBtn).color;
        if (color && color !== "transparent" && color !== "rgba(0, 0, 0, 0)") {
          const match = color.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
          if (match) {
            const luminance =
              0.2126 * Number(match[1]) +
              0.7152 * Number(match[2]) +
              0.0722 * Number(match[3]);
            return luminance > 160;
          }
        }
      }
    } catch {
      // Fallback to page theme detection.
    }
    return isDarkPage();
  }

  function insertYouTubeShortsButton(rail, host) {
    const pivotChild = Array.from(rail.children).find((child) =>
      child.matches?.("pivot-button-view-model, #pivot-button, ytd-reel-player-header-renderer")
    );
    if (pivotChild) {
      if (host.parentElement !== rail || host.nextElementSibling !== pivotChild) {
        rail.insertBefore(host, pivotChild);
      }
      return;
    }
    if (host.parentElement !== rail) {
      rail.appendChild(host);
    }
  }

  function parseCssPx(value) {
    if (typeof value !== "string") return null;
    const match = value.trim().match(/^(-?\d+(?:\.\d+)?)px$/);
    if (!match) return null;
    const num = Number(match[1]);
    return Number.isFinite(num) ? num : null;
  }

  function isVisibleCssColor(color) {
    return Boolean(
      typeof color === "string" &&
        color &&
        color !== "transparent" &&
        color !== "rgba(0, 0, 0, 0)"
    );
  }

  function colorLuminance(color) {
    if (typeof color !== "string") return null;
    const match = color.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
    if (!match) return null;
    return 0.2126 * Number(match[1]) + 0.7152 * Number(match[2]) + 0.0722 * Number(match[3]);
  }

  function containerHasGap(container, axis = "column") {
    try {
      const style = getComputedStyle(container);
      const display = String(style.display || "");
      if (display && !display.includes("flex") && !display.includes("grid")) {
        return false;
      }
      const raw =
        axis === "row"
          ? style.rowGap || style.gap
          : style.columnGap || style.gap;
      const px = parseCssPx(raw);
      return px !== null && px >= 4;
    } catch {
      return false;
    }
  }

  function setHostCssVar(host, name, value) {
    if (!host?.style?.setProperty || !value) return;
    host.style.setProperty(name, value);
  }

  function applyYouTubeWatchMetrics(host, container) {
    const shareBtn = container.querySelector(
      'button[aria-label*="Share"], button[aria-label*="分享"], button[aria-label*="共有"], button[aria-label*="Partager"], button[aria-label*="Teilen"]'
    );
    const nativeBtn =
      shareBtn ||
      container.querySelector(
        "#top-level-buttons-computed yt-button-view-model button, #top-level-buttons-computed ytd-button-renderer button, yt-button-view-model button, ytd-button-renderer button, button.yt-spec-button-shape-next"
      ) ||
      container.querySelector("button");

    let dark = isDarkPage();
    let iconOnly = false;
    let heightPx = "36px";
    if (nativeBtn) {
      try {
        const rect = nativeBtn.getBoundingClientRect();
        if (rect.width > 0 && rect.height > 0 && rect.width <= rect.height + 10) {
          iconOnly = true;
        } else if (
          nativeBtn.classList?.contains("yt-spec-button-shape-next--icon-button") ||
          nativeBtn.classList?.contains("ytSpecButtonShapeNextIconButton")
        ) {
          iconOnly = true;
        }
        const cs = getComputedStyle(nativeBtn);
        if (isVisibleCssColor(cs.color)) {
          setHostCssVar(host, "--sd-yt-color", cs.color);
          const lum = colorLuminance(cs.color);
          if (lum !== null) dark = lum > 150;
        }
        if (isVisibleCssColor(cs.backgroundColor)) {
          setHostCssVar(host, "--sd-yt-bg", cs.backgroundColor);
        }
        const h = parseCssPx(cs.height) ?? (rect.height > 0 ? rect.height : null);
        if (h !== null && h >= 32 && h <= 44) {
          heightPx = `${Math.round(h)}px`;
          setHostCssVar(host, "--sd-yt-height", heightPx);
        }
        const br = parseCssPx(cs.borderRadius);
        if (br !== null && br >= 8) {
          setHostCssVar(host, "--sd-yt-radius", `${Math.round(br)}px`);
        }
        if (cs.fontFamily) {
          setHostCssVar(host, "--sd-yt-font", cs.fontFamily);
        }
      } catch {
        // Keep CSS fallbacks.
      }
    }

    if (containerHasGap(container, "column")) {
      setHostCssVar(host, "--sd-yt-gap", "0px");
    } else {
      let gapPx = "8px";
      const nativeChildren = Array.from(container.children).filter(
        (el) => !el.hasAttribute?.(BUTTON_HOST_ATTR) && el !== container.children[0]
      );
      for (let i = nativeChildren.length - 1; i >= 0; i -= 1) {
        try {
          const ml = parseCssPx(getComputedStyle(nativeChildren[i]).marginLeft);
          if (ml !== null && ml >= 4 && ml <= 16) {
            gapPx = `${Math.round(ml)}px`;
            break;
          }
        } catch {
          // Keep checking or fall back to default 8px gap.
        }
      }
      setHostCssVar(host, "--sd-yt-gap", gapPx);
    }

    // ytd-menu-renderer[has-flexible-items][safe-area] gives .top-level-buttons
    // margin-bottom: 8px and stretches sibling flex items to buttonHeight + 8px
    // while native buttons stay top-aligned. Pin the host directly via inline
    // styles (higher priority than any light-DOM rules) so it doesn't stretch
    // and center the button downward by 4px.
    const alignSelf = container.id === "top-level-buttons-computed" ? "center" : "flex-start";
    setHostCssVar(host, "--sd-yt-align-self", alignSelf);
    setHostCssVar(host, "align-self", alignSelf);
    setHostCssVar(host, "align-items", "flex-start");
    setHostCssVar(host, "height", heightPx);
    setHostCssVar(host, "margin-top", "0px");
    setHostCssVar(host, "margin-bottom", "0px");

    const btn = host.shadowRoot?.querySelector("button");
    if (btn) {
      btn.classList.toggle("dark", dark);
      btn.classList.toggle("is-icon-only", iconOnly);
    }
  }

  function findYouTubeWatchActionBar() {
    const menuRenderers = [
      document.querySelector("ytd-watch-metadata #actions ytd-menu-renderer"),
      document.querySelector("#above-the-fold #actions ytd-menu-renderer"),
      document.querySelector("#menu-container ytd-menu-renderer"),
    ].filter(Boolean);
    const visibleMenu = pickMostVisibleElement(menuRenderers);
    if (visibleMenu) return visibleMenu;

    const topButtonBars = [
      document.querySelector("ytd-watch-metadata #actions #top-level-buttons-computed"),
      document.querySelector("#above-the-fold #actions #top-level-buttons-computed"),
      document.querySelector("#menu-container #top-level-buttons-computed"),
    ].filter(Boolean);
    const visibleTopBar = pickMostVisibleElement(topButtonBars);
    if (visibleTopBar) {
      const parent = visibleTopBar.parentElement;
      if (
        parent &&
        isVisibleElement(parent) &&
        parent.querySelector("#flexible-item-buttons, #button-shape")
      ) {
        return parent;
      }
      return visibleTopBar;
    }

    return menuRenderers[0] || topButtonBars[0] || null;
  }

  function insertYouTubeWatchButton(container, host) {
    if (host.parentElement !== container || host.nextElementSibling !== null) {
      container.appendChild(host);
    }
  }

  function applyYouTubeShortsMetrics(host, rail) {
    const dark = isShortsRailDark(rail);
    const nativeBtn =
      rail.querySelector(
        "like-button-view-model button, button.yt-spec-button-shape-next--icon-button, button"
      );
    let sizePx = 48;
    let btnColor = null;
    let btnBg = null;
    let btnBlur = null;
    if (nativeBtn) {
      try {
        const rect = nativeBtn.getBoundingClientRect();
        if (rect.width >= 40 && rect.width <= 54) {
          sizePx = Math.round(rect.width);
        }
        const cs = getComputedStyle(nativeBtn);
        if (isVisibleCssColor(cs.color)) btnColor = cs.color;
        if (isVisibleCssColor(cs.backgroundColor)) btnBg = cs.backgroundColor;
        if (cs.backdropFilter && cs.backdropFilter !== "none") btnBlur = cs.backdropFilter;
      } catch {
        // Keep CSS defaults.
      }
    }

    let labelColor = null;
    let labelShadow = null;
    const labelEl = rail.querySelector(
      '.yt-spec-button-shape-with-label__label, span[role="text"], label'
    );
    if (labelEl) {
      try {
        const lcs = getComputedStyle(labelEl);
        if (isVisibleCssColor(lcs.color)) labelColor = lcs.color;
        if (lcs.textShadow && lcs.textShadow !== "none") labelShadow = lcs.textShadow;
      } catch {
        // Keep CSS defaults.
      }
    }

    let marginBottom = "16px";
    if (containerHasGap(rail, "row")) {
      marginBottom = "0px";
    } else {
      const sibling = Array.from(rail.children).find(
        (el) =>
          !el.hasAttribute?.(BUTTON_HOST_ATTR) &&
          !el.matches?.("pivot-button-view-model, #pivot-button")
      );
      if (sibling) {
        try {
          const mb = parseCssPx(getComputedStyle(sibling).marginBottom);
          const pt = parseCssPx(getComputedStyle(sibling).paddingTop);
          const spaced = mb && mb >= 4 ? mb : pt && pt >= 4 ? pt : null;
          if (spaced !== null && spaced <= 24) {
            marginBottom = `${Math.round(spaced)}px`;
          }
        } catch {
          // Keep default 16px rhythm.
        }
      }
    }

    host.style.cssText = `display:flex;justify-content:center;align-items:center;width:${sizePx}px;margin:0 0 ${marginBottom} 0;flex-shrink:0;`;
    setHostCssVar(host, "--sd-yts-size", `${sizePx}px`);
    setHostCssVar(host, "--sd-yts-mb", marginBottom);
    setHostCssVar(host, "--sd-yts-color", btnColor);
    setHostCssVar(host, "--sd-yts-bg", btnBg);
    setHostCssVar(host, "--sd-yts-blur", btnBlur);
    setHostCssVar(host, "--sd-yts-label-color", labelColor);
    setHostCssVar(host, "--sd-yts-shadow", labelShadow);
    host.shadowRoot?.querySelector("button")?.classList.toggle("dark", dark);
  }

  // --- Site 1: YouTube (Watch + Shorts) ---
  function injectYouTube() {
    const path = location.pathname;
    if (path === "/watch") {
      document
        .querySelectorAll(`[${BUTTON_HOST_ATTR}="youtube-shorts"]`)
        .forEach((node) => node.remove());
      const container = findYouTubeWatchActionBar();
      const existingHosts = Array.from(
        document.querySelectorAll(`[${BUTTON_HOST_ATTR}="youtube"]`)
      );
      let existing = null;
      for (const host of existingHosts) {
        if (container && container.contains(host) && !existing) {
          existing = host;
        } else {
          host.remove();
        }
      }
      if (!container) return;

      if (existing) {
        insertYouTubeWatchButton(container, existing);
        applyYouTubeWatchMetrics(existing, container);
        return;
      }

      const btn = createInlineButton({
        variant: "youtube",
        source: "youtube",
        label: "下载",
        iconStyle: "youtube",
        title: "使用 SuperDownloader 下载此视频（按住 Option/Alt 可选画质）",
        resolveUrl: () => Adapters.resolveYouTubeUrl(location.href),
      });
      insertYouTubeWatchButton(container, btn);
      applyYouTubeWatchMetrics(btn, container);
      return;
    }

    if (path.startsWith("/shorts/")) {
      document
        .querySelectorAll(`[${BUTTON_HOST_ATTR}="youtube"]`)
        .forEach((node) => node.remove());
      const rail = findYouTubeShortsActionRail();
      const existingHosts = Array.from(
        document.querySelectorAll(`[${BUTTON_HOST_ATTR}="youtube-shorts"]`)
      );
      let mountedHost = null;
      for (const host of existingHosts) {
        if (rail && host.parentElement === rail && !mountedHost) {
          mountedHost = host;
        } else {
          host.remove();
        }
      }
      if (!rail) return;

      if (mountedHost) {
        applyYouTubeShortsMetrics(mountedHost, rail);
        insertYouTubeShortsButton(rail, mountedHost);
        return;
      }

      const dark = isShortsRailDark(rail);
      const btn = createInlineButton({
        variant: "youtube-shorts",
        source: "youtube-shorts",
        label: "下载",
        circular: true,
        iconStyle: "solid",
        dark,
        title: "使用 SuperDownloader 下载此 Shorts（按住 Option/Alt 可选画质）",
        resolveUrl: () => Adapters.resolveYouTubeUrl(location.href),
      });
      insertYouTubeShortsButton(rail, btn);
      applyYouTubeShortsMetrics(btn, rail);
      return;
    }

    document
      .querySelectorAll(
        `[${BUTTON_HOST_ATTR}="youtube"], [${BUTTON_HOST_ATTR}="youtube-shorts"]`
      )
      .forEach((node) => node.remove());
  }

  // --- Site 2: Instagram (Posts, Reels, Carousels) ---
  function detectInstagramCarouselIndex(container) {
    const dots = container.querySelectorAll('div[role="tablist"] > div, ._acnb');
    if (dots.length <= 1) return null;
    for (let i = 0; i < dots.length; i += 1) {
      const dot = dots[i];
      if (
        dot.getAttribute("aria-selected") === "true" ||
        dot.classList.contains("_acnf")
      ) {
        return i + 1;
      }
    }
    return null;
  }

  function findInstagramPermalink(container) {
    const link = container.querySelector(
      'a[href*="/p/"], a[href*="/reel/"], a[href*="/reels/"], a[href*="/tv/"]'
    );
    return link?.getAttribute("href") || location.href;
  }

  function applyInstagramMetrics(host, saveSvg) {
    let dark = isDarkPage();
    if (saveSvg) {
      try {
        const cs = getComputedStyle(saveSvg);
        if (isVisibleCssColor(cs.color)) {
          setHostCssVar(host, "--sd-ig-color", cs.color);
          const lum = colorLuminance(cs.color);
          if (lum !== null) dark = lum > 150;
        }
        const btnEl = saveSvg.closest('button, [role="button"]');
        if (btnEl) {
          const rect = btnEl.getBoundingClientRect();
          if (rect.width >= 32 && rect.width <= 44) {
            setHostCssVar(host, "--sd-ig-size", `${Math.round(rect.width)}px`);
          }
        }
      } catch {
        // Keep CSS defaults.
      }
    }
    host.shadowRoot?.querySelector("button")?.classList.toggle("dark", dark);
  }

  function injectInstagram() {
    const containers = Array.from(
      document.querySelectorAll('article, div[role="dialog"]')
    );
    for (const container of containers) {
      const saveSvg = container.querySelector(
        'svg[aria-label*="Save"], svg[aria-label*="Remove"], svg[aria-label*="保存"], svg[aria-label*="收藏"]'
      );
      const existing = container.querySelector(`[${BUTTON_HOST_ATTR}="instagram"]`);
      if (existing) {
        applyInstagramMetrics(existing, saveSvg);
        continue;
      }

      const section = saveSvg?.closest("section") || container.querySelector("section");
      if (!section) continue;

      const saveControl = saveSvg?.closest('button, [role="button"]') || saveSvg?.closest("div");
      const saveSlotParent = saveControl?.parentElement;
      const actionBar = saveSlotParent || section.querySelector("div");
      if (!actionBar || hasHostInside(actionBar, "instagram")) continue;

      const btn = createInlineButton({
        variant: "instagram",
        source: "instagram",
        title: "使用 SuperDownloader 下载此内容（按住 Option/Alt 可选画质）",
        resolveUrl: () => {
          const href = findInstagramPermalink(container);
          const idx = detectInstagramCarouselIndex(container);
          return Adapters.resolveInstagramUrl(location.href, href, idx);
        },
      });
      if (saveControl && saveControl.parentElement === actionBar) {
        actionBar.insertBefore(btn, saveControl);
      } else {
        actionBar.appendChild(btn);
      }
      applyInstagramMetrics(btn, saveSvg);
    }
  }

  // --- Site 3: X / Twitter ---
  const TWITTER_EMBEDDED_FRAME_SELECTOR = '[data-slot="embedded-tweet-frame"]';
  const TWITTER_QUOTED_SELECTOR =
    '[data-slot="embedded-tweet-frame"], div[tabindex="0"][role="link"]';

  function isInsideQuotedTweet(element, article) {
    if (!element || !article) return false;
    const quoted = element.closest?.(TWITTER_QUOTED_SELECTOR);
    if (quoted && quoted !== article && article.contains(quoted)) {
      return true;
    }
    const closestArticle = element.closest?.("article");
    if (closestArticle && closestArticle !== article && article.contains(closestArticle)) {
      return true;
    }
    return false;
  }

  function queryElementsDeep(root, selector, { excludeQuotedFrom = null } = {}) {
    const results = [];
    const visited = new Set();

    const walk = (node, inheritedQuoted) => {
      if (!node || visited.has(node)) return;
      visited.add(node);

      const isEl = node.nodeType === 1;
      let inQuoted = inheritedQuoted;
      if (isEl && node !== root) {
        if (node.hasAttribute?.(BUTTON_HOST_ATTR)) return;
        if (excludeQuotedFrom) {
          if (
            node.matches?.(TWITTER_QUOTED_SELECTOR) ||
            (node.tagName === "ARTICLE" && node !== excludeQuotedFrom)
          ) {
            inQuoted = true;
          }
        }
        if (!inQuoted && node.matches?.(selector)) {
          results.push(node);
        }
      }

      if (isEl && node.shadowRoot) {
        walk(node.shadowRoot, inQuoted);
      }

      const children = node.children || [];
      for (let i = 0; i < children.length; i += 1) {
        walk(children[i], inQuoted);
      }
    };

    walk(root, false);
    return results;
  }

  function findTweetActionBar(container) {
    const anchor = container.querySelector(
      '[data-engagement-action="share"], [data-engagement-action="bookmark"], [data-engagement-action="like"], [data-engagement-action="retweet"], [data-engagement-action="reply"], [data-testid="bookmark"], [data-testid="removeBookmark"], [data-testid="like"], [data-testid="unlike"], [data-testid="retweet"], [data-testid="unretweet"], [data-testid="reply"]'
    );
    const group = anchor?.closest('[role="group"]');
    if (group && container.contains(group) && !isInsideQuotedTweet(group, container)) {
      return group;
    }

    const groups = Array.from(container.querySelectorAll('[role="group"]')).filter(
      (g) => !isInsideQuotedTweet(g, container)
    );
    return groups.length > 0 ? groups[groups.length - 1] : null;
  }

  function findTweetStatusHref(article) {
    const times = Array.from(article.querySelectorAll("time"));
    for (const timeEl of times) {
      if (isInsideQuotedTweet(timeEl, article)) continue;
      const timeLink = timeEl.closest('a[href*="/status/"]');
      if (timeLink && !isInsideQuotedTweet(timeLink, article)) {
        return timeLink.getAttribute("href");
      }
    }

    const statusLinks = Array.from(article.querySelectorAll('a[href*="/status/"]')).filter(
      (link) => !isInsideQuotedTweet(link, article)
    );
    const pureStatusLink = statusLinks.find((link) => {
      const href = link.getAttribute("href") || "";
      return /^\/(?:[A-Za-z0-9_]+|i\/web)\/status\/\d+(?:[?#]|$)/.test(href);
    });
    if (pureStatusLink) return pureStatusLink.getAttribute("href");
    if (statusLinks.length > 0) return statusLinks[0].getAttribute("href");

    const wrapperHref = article.parentElement?.getAttribute("data-href");
    if (wrapperHref && /\/status\/\d+/.test(wrapperHref)) return wrapperHref;

    if (/\/status\/\d+/.test(location.pathname)) return location.pathname;
    return null;
  }

  function findTweetShareButton(actionGroup) {
    const explicit = actionGroup.querySelector(
      'button[data-engagement-action="share"], [data-engagement-action="share"] button, button[data-testid="share"], button[aria-label*="Share"], button[aria-label*="分享"], button[aria-label*="共有"], button[aria-label*="共享"]'
    );
    if (explicit) return explicit;
    const buttons = Array.from(actionGroup.querySelectorAll("button"));
    for (let i = buttons.length - 1; i >= 0; i -= 1) {
      const testId = buttons[i].getAttribute("data-testid") || "";
      const action =
        buttons[i].getAttribute("data-engagement-action") ||
        buttons[i].closest("[data-engagement-action]")?.getAttribute("data-engagement-action") ||
        "";
      if (
        ![
          "reply",
          "retweet",
          "unretweet",
          "like",
          "unlike",
          "bookmark",
          "removeBookmark",
          "generic",
        ].includes(testId || action)
      ) {
        return buttons[i];
      }
    }
    return buttons.length > 0 ? buttons[buttons.length - 1] : null;
  }

  function insertTwitterButton(actionGroup, host, shareBtn) {
    if (shareBtn && actionGroup.contains(shareBtn)) {
      const bookmarkBtn = actionGroup.querySelector(
        '[data-engagement-action="bookmark"], [data-testid="bookmark"], [data-testid="removeBookmark"]'
      );
      let shareWrapper = shareBtn;
      while (
        shareWrapper.parentElement &&
        shareWrapper.parentElement !== actionGroup &&
        (!bookmarkBtn || !shareWrapper.parentElement.contains(bookmarkBtn))
      ) {
        shareWrapper = shareWrapper.parentElement;
      }
      const parent = shareWrapper.parentElement;
      if (parent && actionGroup.contains(parent)) {
        parent.insertBefore(host, shareWrapper.nextSibling);
        return;
      }
    }
    actionGroup.appendChild(host);
  }

  function detectNativeTwitterMetrics(actionGroup, shareBtn) {
    const target =
      shareBtn?.querySelector("svg") ||
      shareBtn ||
      actionGroup.querySelector(
        '[data-engagement-action="bookmark"] svg, [data-engagement-action="reply"] svg, [data-testid="bookmark"] svg, [data-testid="reply"] svg'
      );
    let color = null;
    let btnSize = null;
    let iconSize = null;

    if (target) {
      try {
        const computed = getComputedStyle(target).color;
        if (computed && computed !== "rgba(0, 0, 0, 0)" && computed !== "transparent") {
          color = computed;
        }
      } catch {
        // Fallback to CSS default color.
      }
    }
    if (shareBtn) {
      try {
        const rect = shareBtn.getBoundingClientRect();
        if (rect.width >= 30 && rect.width <= 46) {
          btnSize = `${Math.round(rect.width)}px`;
          iconSize = rect.width >= 39 ? "20px" : "18.75px";
        }
      } catch {
        // Fallback to CSS default size.
      }
    }
    return { color, btnSize, iconSize };
  }

  function inspectTwitterArticle(article, statusInfo) {
    const directCandidates = [];
    const seenKeys = new Set();
    let hasVideo = false;
    let hasCard = false;
    let hasSensitiveInterstitial = false;

    const addDirect = (entry) => {
      if (!entry || !entry.url || seenKeys.has(entry.key)) return;
      seenKeys.add(entry.key);
      directCandidates.push(entry);
    };

    const allImgs = queryElementsDeep(article, "img[src]", { excludeQuotedFrom: article });
    for (const img of allImgs) {
      const src = img.getAttribute("src") || img.src || "";
      if (!src) continue;
      if (
        src.includes("pbs.twimg.com/profile_images/") ||
        src.includes("pbs.twimg.com/emoji/") ||
        src.includes("abs-0.twimg.com/emoji/")
      ) {
        continue;
      }

      const gif = Adapters.normalizeTwitterGifUrl(src);
      if (gif) {
        addDirect(gif);
        continue;
      }

      if (
        src.includes("/ext_tw_video_thumb/") ||
        src.includes("/amplify_video_thumb/") ||
        src.includes("/amplify_tw_video_thumb/")
      ) {
        hasVideo = true;
        continue;
      }

      if (src.includes("pbs.twimg.com/media/")) {
        if (
          img.closest?.('div[data-testid="previewInterstitial"]') ||
          img.closest?.('div[data-testid="videoPlayer"]') ||
          img.closest?.('[data-testid="card.wrapper"]')
        ) {
          if (img.closest?.('div[data-testid="videoPlayer"]')) {
            hasVideo = true;
          }
          continue;
        }
        addDirect(Adapters.normalizeTwitterImageUrl(src));
      }
    }

    const videos = queryElementsDeep(article, "video", { excludeQuotedFrom: article });
    for (const video of videos) {
      const srcCandidates = [
        video.getAttribute("src"),
        video.src,
        video.currentSrc,
        ...Array.from(video.querySelectorAll("source")).map((el) => el.getAttribute("src") || el.src),
      ].filter(Boolean);
      let matchedGif = false;
      for (const src of srcCandidates) {
        const gif = Adapters.normalizeTwitterGifUrl(src);
        if (gif) {
          addDirect({
            ...gif,
            thumbnail:
              video.poster && video.poster.startsWith("https://pbs.twimg.com/")
                ? video.poster
                : gif.thumbnail,
          });
          matchedGif = true;
          break;
        }
      }
      if (!matchedGif && video.poster) {
        const gifFromPoster = Adapters.normalizeTwitterGifUrl(video.poster);
        if (gifFromPoster) {
          addDirect(gifFromPoster);
          matchedGif = true;
        }
      }
      if (!matchedGif) {
        hasVideo = true;
      }
    }

    for (const interstitial of article.querySelectorAll('div[data-testid="previewInterstitial"]')) {
      if (!isInsideQuotedTweet(interstitial, article)) {
        hasSensitiveInterstitial = true;
        break;
      }
    }

    for (const card of article.querySelectorAll('[data-testid="card.wrapper"]')) {
      if (!isInsideQuotedTweet(card, article)) {
        hasCard = true;
        break;
      }
    }

    const canDirectDownload =
      !hasVideo &&
      !hasCard &&
      directCandidates.length > 0 &&
      !(hasSensitiveInterstitial && directCandidates.length === 0);

    const directMedia = canDirectDownload
      ? directCandidates.map((item, idx) => ({
          url: item.url,
          mediaType: item.mediaType,
          filename: Adapters.buildTwitterDirectFilename({
            userId: statusInfo?.userId,
            postId: statusInfo?.postId,
            mediaType: item.mediaType,
            index: idx + 1,
            ext: item.ext,
          }),
          ...(item.thumbnail ? { thumbnail: item.thumbnail } : {}),
        }))
      : [];

    let hasDownloadableMedia =
      directCandidates.length > 0 || hasVideo || hasCard || hasSensitiveInterstitial;

    if (!hasDownloadableMedia) {
      const hasPhotoOrVideoLink = Array.from(
        article.querySelectorAll('a[href*="/photo/"], a[href*="/video/"]')
      ).some((el) => !isInsideQuotedTweet(el, article));
      if (
        hasPhotoOrVideoLink ||
        article.querySelector(
          '[data-testid="tweetPhoto"], [data-testid="videoPlayer"], [data-testid="videoComponent"], video, [data-testid="card.wrapper"]'
        )
      ) {
        hasDownloadableMedia = true;
      }
    }

    if (!hasDownloadableMedia && statusInfo) {
      const pageStatus = Adapters.parseTwitterStatusUrl(location.href);
      if (pageStatus && pageStatus.postId === statusInfo.postId) {
        hasDownloadableMedia = true;
      }
    }

    return {
      hasDownloadableMedia,
      directMedia,
    };
  }

  function resolveTweetTitle(article, statusInfo) {
    const legacyText = article.querySelector('[data-testid="tweetText"]')?.textContent?.trim();
    const modernText = Array.from(
      article.querySelectorAll('div[dir="auto"].whitespace-pre-wrap, div[lang][dir="auto"]')
    )
      .find((el) => !isInsideQuotedTweet(el, article) && el.textContent?.trim())
      ?.textContent?.trim();
    const legacyAuthor = article
      .querySelector('[data-testid="User-Name"]')
      ?.textContent?.split("·")[0]
      ?.trim();
    const fallback = statusInfo ? `@${statusInfo.userId} - ${statusInfo.postId}` : document.title;
    return (legacyText || modernText || legacyAuthor || fallback || "").slice(0, 120);
  }

  function syncTwitterButtonStates() {
    document
      .querySelectorAll(`[${BUTTON_HOST_ATTR}="twitter"][${TWITTER_POST_ID_ATTR}]`)
      .forEach((host) => {
        if (typeof host.__sdSyncState === "function") {
          host.__sdSyncState();
        }
      });
  }

  function createTwitterActionButton({ article, actionGroup, statusInfo, shareBtn, canDirect }) {
    const host = document.createElement("span");
    host.setAttribute(BUTTON_HOST_ATTR, "twitter");
    host.setAttribute(TWITTER_POST_ID_ATTR, statusInfo.postId);
    host.style.order = "99";

    const applyNativeMetrics = () => {
      const { color, btnSize, iconSize } = detectNativeTwitterMetrics(actionGroup, shareBtn);
      if (color) host.style.setProperty("--sd-x-color", color);
      if (btnSize) host.style.setProperty("--sd-x-btn-size", btnSize);
      if (iconSize) host.style.setProperty("--sd-x-icon-size", iconSize);
    };
    applyNativeMetrics();

    const shadow = host.attachShadow({ mode: "open" });
    const style = document.createElement("style");
    style.textContent = INLINE_STYLES;

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `v-twitter${isDarkPage() ? " dark" : ""}`;

    let currentState = downloadedTwitterPostIds.has(statusInfo.postId) ? "completed" : "idle";
    let failResetTimer = null;

    const titleForState = (state) => {
      if (state === "completed") {
        return "已下载此推文媒体（点击重新下载，按住 Option/Alt 可选画质）";
      }
      if (state === "loading") {
        return "正在加入 SuperDownloader 下载队列...";
      }
      if (state === "failed") {
        return "下载发送失败，点击重试";
      }
      return canDirect
        ? "一键直链秒下此推文图片/GIF（按住 Option/Alt 可选画质）"
        : "一键后台下载此推文媒体（按住 Option/Alt 可选画质）";
    };

    const setVisual = (state) => {
      currentState = state;
      const iconKind =
        state === "loading"
          ? "twitter-loading"
          : state === "completed"
            ? "twitter-completed"
            : state === "failed"
              ? "twitter-failed"
              : "twitter-idle";
      btn.classList.toggle("is-completed", state === "completed");
      btn.classList.toggle("is-failed", state === "failed");
      btn.disabled = state === "loading";
      const label = titleForState(state);
      btn.title = label;
      btn.setAttribute("aria-label", label);
      btn.replaceChildren(createSvgIcon(iconKind));
    };

    host.__sdSyncState = () => {
      if (currentState === "loading") return;
      applyNativeMetrics();
      btn.classList.toggle("dark", isDarkPage());
      const isDownloaded = downloadedTwitterPostIds.has(statusInfo.postId);
      if (isDownloaded && currentState !== "completed") {
        setVisual("completed");
      }
    };

    setVisual(currentState);

    const stopCardNavigation = (event) => {
      event.stopPropagation();
    };
    btn.addEventListener("pointerdown", stopCardNavigation);
    btn.addEventListener("mousedown", stopCardNavigation);

    btn.addEventListener("click", async (event) => {
      event.preventDefault();
      event.stopPropagation();
      if (currentState === "loading") return;
      if (failResetTimer) {
        clearTimeout(failResetTimer);
        failResetTimer = null;
      }

      const wasDownloaded = downloadedTwitterPostIds.has(statusInfo.postId);
      const latestInspection = inspectTwitterArticle(article, statusInfo);
      const usePicker = Boolean(event.altKey) || settings.clickMode === "picker";
      const directMedia = usePicker ? undefined : latestInspection.directMedia;
      const titleHint = resolveTweetTitle(article, statusInfo);

      setVisual("loading");
      const result = await dispatchDownload(statusInfo.canonicalUrl, {
        source: "twitter",
        title: titleHint,
        forcePicker: Boolean(event.altKey),
        directMedia,
      });

      if (result.ok) {
        downloadedTwitterPostIds.add(statusInfo.postId);
        if (usePicker) {
          try {
            chrome.runtime.sendMessage({
              type: "markTwitterPostDownloaded",
              postId: statusInfo.postId,
            });
          } catch {
            // Ignore extension context errors.
          }
        }
        setVisual("completed");
        syncTwitterButtonStates();
        showToast(
          wasDownloaded
            ? `重新下载：${result.message || "已加入下载队列"}`
            : result.message || "已加入后台下载队列"
        );
      } else {
        setVisual("failed");
        showToast(result.message || "发送失败，请检查桌面端连接", true);
        failResetTimer = setTimeout(() => {
          failResetTimer = null;
          setVisual(downloadedTwitterPostIds.has(statusInfo.postId) ? "completed" : "idle");
        }, 2800);
      }
    });

    shadow.append(style, btn);
    return host;
  }

  function injectTwitterContainer(container, fallbackStatusInfo = null) {
    const actionGroup = findTweetActionBar(container);
    if (!actionGroup || hasHostInside(actionGroup, "twitter")) return;

    const statusHref = findTweetStatusHref(container);
    const statusInfo =
      (statusHref ? Adapters.parseTwitterStatusUrl(location.href, statusHref) : null) ||
      fallbackStatusInfo;
    if (!statusInfo) return;

    const inspection = inspectTwitterArticle(container, statusInfo);
    if (!inspection.hasDownloadableMedia) return;

    const shareBtn = findTweetShareButton(actionGroup);
    const btn = createTwitterActionButton({
      article: container,
      actionGroup,
      statusInfo,
      shareBtn,
      canDirect: inspection.directMedia.length > 0,
    });
    insertTwitterButton(actionGroup, btn, shareBtn);
  }

  function injectTwitter() {
    const articles = document.querySelectorAll('article[data-testid="tweet"], article');
    for (const article of articles) {
      if (article.closest(TWITTER_EMBEDDED_FRAME_SELECTOR)) continue;
      if (article.parentElement?.closest("article")) continue;
      injectTwitterContainer(article);
    }

    const pageStatus = Adapters.parseTwitterStatusUrl(location.href);
    if (pageStatus) {
      const modals = document.querySelectorAll('[role="dialog"][aria-modal="true"]');
      for (const modal of modals) {
        if (modal.querySelector("article")) continue;
        injectTwitterContainer(modal, pageStatus);
      }
    }

    syncTwitterButtonStates();
  }

  function applyRedditMetrics(host, target, isPostRoot) {
    let dark = isDarkPage();
    if (!isPostRoot) {
      const siblingBtn = target.querySelector('button, a[role="button"]');
      if (siblingBtn) {
        try {
          const cs = getComputedStyle(siblingBtn);
          if (isVisibleCssColor(cs.color)) {
            setHostCssVar(host, "--sd-reddit-color", cs.color);
            const lum = colorLuminance(cs.color);
            if (lum !== null) dark = lum > 150;
          }
          if (isVisibleCssColor(cs.backgroundColor)) {
            setHostCssVar(host, "--sd-reddit-bg", cs.backgroundColor);
          }
          const h = parseCssPx(cs.height);
          if (h !== null && h >= 28 && h <= 36) {
            setHostCssVar(host, "--sd-reddit-height", `${Math.round(h)}px`);
          }
        } catch {
          // Keep CSS defaults.
        }
      }
      setHostCssVar(
        host,
        "--sd-reddit-gap",
        containerHasGap(target, "column") ? "0px" : "8px"
      );
    } else {
      host.style.margin = "8px 0 8px 16px";
    }
    host.shadowRoot?.querySelector("button")?.classList.toggle("dark", dark);
  }

  // --- Site 4: Reddit (New Shreddit + Old Reddit) ---
  function injectReddit() {
    const posts = document.querySelectorAll("shreddit-post[permalink]");
    for (const post of posts) {
      const permalink = post.getAttribute("permalink");
      if (!permalink) continue;
      const postType = (post.getAttribute("post-type") || "").toLowerCase();
      const isDetail = location.pathname.includes("/comments/");
      const hasMedia =
        isDetail ||
        ["video", "image", "gallery", "gif", "multi_media", "link"].includes(postType) ||
        Boolean(post.querySelector("video, shreddit-player, gallery-carousel, img[src*='redd.it']"));
      if (!hasMedia) continue;

      const shadowActionRow = post.shadowRoot?.querySelector(
        'div[data-testid="action-row"], .shreddit-post-container [data-testid="action-row"], .shreddit-post-container > div:last-child'
      );
      const target =
        shadowActionRow ||
        post.querySelector('[slot="action-row"], [slot="credit-bar"]') ||
        post;
      if (!target || hasHostInside(target, "reddit") || hasHostInside(post, "reddit")) continue;

      const btn = createInlineButton({
        variant: "reddit",
        source: "reddit",
        label: "下载",
        title: "使用 SuperDownloader 下载此 Reddit 帖子（按住 Option/Alt 可选画质）",
        resolveUrl: () => Adapters.resolveRedditUrl(location.href, permalink),
      });
      target.appendChild(btn);
      applyRedditMetrics(btn, target, target === post);
    }

    const oldThings = document.querySelectorAll(".thing .flat-list.buttons");
    for (const list of oldThings) {
      if (hasHostInside(list, "reddit")) continue;
      const thing = list.closest(".thing");
      const permalink =
        thing?.getAttribute("data-permalink") ||
        thing?.querySelector("a.comments")?.getAttribute("href");
      if (!permalink) continue;

      const li = document.createElement("li");
      const btn = createInlineButton({
        variant: "reddit",
        source: "reddit",
        label: "下载",
        title: "使用 SuperDownloader 解析下载",
        resolveUrl: () => Adapters.resolveRedditUrl(location.href, permalink),
      });
      setHostCssVar(btn, "--sd-reddit-gap", "0px");
      li.appendChild(btn);
      list.appendChild(li);
    }
  }

  // --- Site 5: Douyin ---
  function injectDouyin() {
    const diggButtons = document.querySelectorAll('[data-e2e="video-player-digg"]');
    for (const digg of diggButtons) {
      const rail = digg.parentElement;
      if (!rail || hasHostInside(rail, "douyin")) continue;
      const activeSlide =
        digg.closest('[data-e2e="feed-active-video"]') ||
        digg.closest("[data-e2e-vid]");
      const itemId = activeSlide?.getAttribute("data-e2e-vid") || null;

      const btn = createInlineButton({
        variant: "douyin",
        source: "douyin",
        label: "下载",
        circular: true,
        iconStyle: "solid",
        dark: true,
        title: "使用 SuperDownloader 解析下载此抖音内容",
        resolveUrl: () => {
          const isNote = location.pathname.startsWith("/note/");
          return Adapters.resolveDouyinUrl(location.href, itemId, isNote);
        },
      });
      btn.style.cssText = "display:flex;justify-content:center;width:100%;";
      rail.appendChild(btn);
    }
  }

  // --- Site 6: Bilibili ---
  function applyBilibiliMetrics(host, toolbar) {
    let dark = isDarkPage();
    const nativeItem = toolbar.querySelector(
      '.video-toolbar-left-item, .video-like, .video-coin, .video-fav, [class*="toolbar"] span'
    );
    const nativeText = toolbar.querySelector(
      ".video-toolbar-item-text, .video-like-info, .video-coin-info, .video-fav-info"
    );
    const nativeSvg = toolbar.querySelector(
      ".video-toolbar-item-icon, .video-toolbar-left-item svg, .video-like svg"
    );
    const textTarget = nativeText || nativeItem;
    if (textTarget) {
      try {
        const cs = getComputedStyle(textTarget);
        if (isVisibleCssColor(cs.color)) {
          setHostCssVar(host, "--sd-bili-color", cs.color);
          const lum = colorLuminance(cs.color);
          if (lum !== null) dark = lum > 150;
        }
        const fs = parseCssPx(cs.fontSize);
        if (fs !== null && fs >= 12 && fs <= 16) {
          setHostCssVar(host, "--sd-bili-font-size", `${Math.round(fs)}px`);
        }
        if (cs.fontWeight) {
          setHostCssVar(host, "--sd-bili-font-weight", cs.fontWeight);
        }
        if (cs.fontFamily) {
          setHostCssVar(host, "--sd-bili-font", cs.fontFamily);
        }
      } catch {
        // Keep CSS defaults.
      }
    }
    if (nativeSvg) {
      try {
        const rect = nativeSvg.getBoundingClientRect();
        if (rect.width >= 20 && rect.width <= 32) {
          setHostCssVar(host, "--sd-bili-icon-size", `${Math.round(rect.width)}px`);
        }
      } catch {
        // Keep 28px default.
      }
    }
    setHostCssVar(host, "--sd-bili-gap", "0px");
    host.shadowRoot?.querySelector("button")?.classList.toggle("dark", dark);
  }

  function injectBilibili() {
    if (!Adapters.isDedicatedDetailPage("bilibili", location.href)) return;
    const toolbar =
      document.querySelector("#arc_toolbar_report .video-toolbar-left-main") ||
      document.querySelector("#arc_toolbar_report .video-toolbar-left") ||
      document.querySelector(".video-toolbar-left") ||
      document.querySelector('[class*="mediainfo_mediaToolbar"]');
    if (!toolbar) return;

    const existing = toolbar.querySelector(`[${BUTTON_HOST_ATTR}="bilibili"]`);
    if (existing) {
      applyBilibiliMetrics(existing, toolbar);
      return;
    }

    const btn = createInlineButton({
      variant: "bilibili",
      source: "bilibili",
      label: "下载",
      iconStyle: "solid",
      title: "使用 SuperDownloader 下载此 B站视频（按住 Option/Alt 可选画质）",
      resolveUrl: () => Adapters.resolveBilibiliUrl(location.href),
    });
    toolbar.appendChild(btn);
    applyBilibiliMetrics(btn, toolbar);
  }

  // --- Site 7: Xiaohongshu ---
  function applyXiaohongshuMetrics(host, bar) {
    let dark = isDarkPage();
    const nativeEl = bar.querySelector(".like-wrapper, .collect-wrapper, .chat-wrapper, span");
    if (nativeEl) {
      try {
        const cs = getComputedStyle(nativeEl);
        if (isVisibleCssColor(cs.color)) {
          setHostCssVar(host, "--sd-xhs-color", cs.color);
          const lum = colorLuminance(cs.color);
          if (lum !== null) dark = lum > 150;
        }
      } catch {
        // Keep CSS defaults.
      }
    }
    setHostCssVar(
      host,
      "--sd-xhs-gap",
      containerHasGap(bar, "column") ? "0px" : "6px"
    );
    host.shadowRoot?.querySelector("button")?.classList.toggle("dark", dark);
  }

  function injectXiaohongshu() {
    const bars = document.querySelectorAll(
      ".interact-container .buttons .left, .engage-bar-style .interactions .left, .engage-bar-style .buttons"
    );
    for (const bar of bars) {
      const existing = bar.querySelector(`[${BUTTON_HOST_ATTR}="xiaohongshu"]`);
      if (existing) {
        applyXiaohongshuMetrics(existing, bar);
        continue;
      }
      const btn = createInlineButton({
        variant: "xiaohongshu",
        source: "xiaohongshu",
        label: "下载",
        title: "使用 SuperDownloader 下载此小红书笔记（按住 Option/Alt 可选画质）",
        resolveUrl: () => Adapters.resolveXiaohongshuUrl(location.href),
      });
      bar.appendChild(btn);
      applyXiaohongshuMetrics(btn, bar);
    }
  }

  // --- Universal Fallback Floating Button ---
  function pageHasMeaningfulMedia() {
    const videos = document.querySelectorAll("video");
    for (const video of videos) {
      const rect = video.getBoundingClientRect();
      if (rect.width >= 160 && rect.height >= 90) return true;
      if (video.currentSrc || video.src) return true;
    }
    const audios = document.querySelectorAll("audio");
    for (const audio of audios) {
      if (audio.currentSrc || audio.src) return true;
    }
    return false;
  }

  function countInlineButtons() {
    let count = document.querySelectorAll(`[${BUTTON_HOST_ATTR}]`).length;
    if (Adapters.detectSite(location.href) === "reddit") {
      document.querySelectorAll("shreddit-post").forEach((post) => {
        if (post.shadowRoot?.querySelector(`[${BUTTON_HOST_ATTR}]`)) {
          count += 1;
        }
      });
    }
    return count;
  }

  function removeFloatingButton() {
    document.getElementById(FLOATING_HOST_ID)?.remove();
  }

  function ensureFloatingButton() {
    if (floatingDismissedForSession) {
      removeFloatingButton();
      return;
    }
    const existingHost = document.getElementById(FLOATING_HOST_ID);
    if (existingHost) {
      existingHost.shadowRoot
        ?.querySelector(".sd-fab-wrap")
        ?.classList.toggle("dark", isDarkPage());
      if (typeof existingHost.__sdSyncState === "function") {
        existingHost.__sdSyncState();
      }
      return;
    }

    const host = document.createElement("div");
    host.id = FLOATING_HOST_ID;
    host.style.cssText =
      "position:fixed;right:20px;bottom:22px;z-index:2147483645;";
    const shadow = host.attachShadow({ mode: "open" });

    const style = document.createElement("style");
    style.textContent = FLOATING_STYLES;

    const wrap = document.createElement("div");
    wrap.className = `sd-fab-wrap${isDarkPage() ? " dark" : ""}`;

    const mainBtn = document.createElement("button");
    mainBtn.type = "button";
    mainBtn.className = "sd-fab-main";
    mainBtn.title = "使用 SuperDownloader 解析当前页面";

    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "sd-fab-close";
    closeBtn.title = "本次浏览隐藏悬浮按钮";
    closeBtn.setAttribute("aria-label", "隐藏悬浮按钮");
    closeBtn.appendChild(createSvgIcon("close"));

    const resolveFloatingUrl = () => {
      const currentSite = Adapters.detectSite(location.href);
      return Adapters.resolveCurrentPageUrl(currentSite, location.href);
    };

    let fabState = isMediaDownloaded(resolveFloatingUrl()) ? "completed" : "idle";
    let fabResetTimer = null;

    const setFabState = (state) => {
      fabState = state;
      const text =
        state === "loading"
          ? "发送中..."
          : state === "success"
            ? "已发送"
            : state === "completed"
              ? "已下载"
              : "下载";
      const iconKind =
        state === "loading"
          ? "loading"
          : state === "success" || state === "completed"
            ? "success"
            : "idle";
      mainBtn.disabled = state === "loading";
      mainBtn.classList.toggle("is-success", state === "success" || state === "completed");
      mainBtn.setAttribute("data-sd-state", state);
      mainBtn.title =
        state === "completed" || state === "success"
          ? "已下载此页面媒体（点击重新下载，按住 Option/Alt 可选画质）"
          : "使用 SuperDownloader 解析当前页面";
      const labelEl = document.createElement("span");
      labelEl.className = "sd-fab-label";
      labelEl.textContent = text;
      mainBtn.replaceChildren(createSvgIcon(iconKind), labelEl);
    };

    host.__sdSyncState = () => {
      if (fabState === "loading" || fabState === "success") return;
      const desired = isMediaDownloaded(resolveFloatingUrl()) ? "completed" : "idle";
      if (fabState !== desired) {
        setFabState(desired);
      }
    };

    setFabState(fabState);

    mainBtn.addEventListener("click", async (event) => {
      if (fabState === "loading") return;
      if (fabResetTimer) {
        clearTimeout(fabResetTimer);
        fabResetTimer = null;
      }
      const currentSite = Adapters.detectSite(location.href);
      const targetUrl = Adapters.resolveCurrentPageUrl(currentSite, location.href);
      const mediaKey = getMediaKey(targetUrl);
      const wasDownloaded = Boolean(mediaKey && downloadedMediaKeys.has(mediaKey));
      setFabState("loading");
      const result = await dispatchDownload(targetUrl, {
        source: `${currentSite}-floating`,
        title: document.title,
        forcePicker: Boolean(event.altKey),
      });
      if (result.ok) {
        if (mediaKey) {
          downloadedMediaKeys.add(mediaKey);
        }
        setFabState("success");
        syncInlineButtonStates();
        showToast(
          wasDownloaded
            ? `重新下载：${result.message || "已加入后台下载队列"}`
            : result.message || "已加入后台下载队列"
        );
        fabResetTimer = setTimeout(() => {
          fabResetTimer = null;
          setFabState(isMediaDownloaded(resolveFloatingUrl()) ? "completed" : "idle");
        }, 1800);
      } else {
        setFabState(isMediaDownloaded(resolveFloatingUrl()) ? "completed" : "idle");
        showToast(result.message || "发送失败，请检查桌面端连接", true);
      }
    });

    closeBtn.addEventListener("click", () => {
      floatingDismissedForSession = true;
      removeFloatingButton();
    });

    wrap.append(mainBtn, closeBtn);
    shadow.append(style, wrap);
    (document.body || document.documentElement).appendChild(host);
  }

  function removeAllInjectedButtons() {
    document.querySelectorAll(`[${BUTTON_HOST_ATTR}]`).forEach((node) => node.remove());
    document.querySelectorAll("shreddit-post").forEach((post) => {
      post.shadowRoot
        ?.querySelectorAll(`[${BUTTON_HOST_ATTR}]`)
        .forEach((node) => node.remove());
    });
    removeFloatingButton();
  }

  function scanAndInject() {
    if (!isEnabledOnCurrentPage()) {
      removeAllInjectedButtons();
      return;
    }

    const site = Adapters.detectSite(location.href);
    if (site === "unsupported") {
      removeAllInjectedButtons();
      return;
    }

    try {
      switch (site) {
        case "youtube":
          injectYouTube();
          break;
        case "instagram":
          injectInstagram();
          break;
        case "twitter":
          injectTwitter();
          break;
        case "reddit":
          injectReddit();
          break;
        case "douyin":
          injectDouyin();
          break;
        case "bilibili":
          injectBilibili();
          break;
        case "xiaohongshu":
          injectXiaohongshu();
          break;
        default:
          break;
      }
    } catch (error) {
      // Keep fallback injection working if a site DOM shape changes.
      console.debug("[SuperDownloader] inline injection error:", error);
    }

    const showFallback = Adapters.shouldShowFallbackButton({
      site,
      href: location.href,
      hasMediaElement: site === "generic" ? pageHasMeaningfulMedia() : false,
      inlineButtonCount: countInlineButtons(),
      fallbackEnabled: settings.fallbackEnabled,
    });

    if (showFallback) {
      ensureFloatingButton();
    } else {
      removeFloatingButton();
    }
    syncInlineButtonStates();
  }

  function scheduleScan(delay = 180) {
    if (scanTimer) return;
    scanTimer = setTimeout(() => {
      scanTimer = null;
      scanAndInject();
    }, delay);
  }

  function handleUrlChange() {
    if (location.href === lastHref) return;
    lastHref = location.href;
    document
      .querySelectorAll(
        `[${BUTTON_HOST_ATTR}="youtube"], [${BUTTON_HOST_ATTR}="bilibili"]`
      )
      .forEach((node) => node.remove());
    scheduleScan(250);
  }

  function loadSettingsAndStart() {
    chrome.runtime.sendMessage({ type: "getSettings" }, (response) => {
      if (!chrome.runtime.lastError && response?.ok && response.settings) {
        settings = response.settings;
      }
      scanAndInject();
      setTimeout(scanAndInject, 900);
    });

    chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
      if (msg && msg.type === "collectPageMedia" && globalThis.SdBatchCollector) {
        try {
          const items = globalThis.SdBatchCollector.collectPageMediaItems(
            document,
            window.location.href
          );
          sendResponse({ ok: true, items });
        } catch (err) {
          sendResponse({ ok: false, error: String(err) });
        }
        return true;
      }
      return false;
    });

    chrome.runtime.sendMessage({ type: "getDownloadedMediaKeys" }, (response) => {
      if (!chrome.runtime.lastError && response?.ok && Array.isArray(response.keys)) {
        downloadedMediaKeys = new Set(response.keys);
        syncInlineButtonStates();
      }
    });

    if (Adapters.detectSite(location.href) === "twitter") {
      chrome.runtime.sendMessage({ type: "getTwitterDownloadedPosts" }, (response) => {
        if (!chrome.runtime.lastError && response?.ok && Array.isArray(response.postIds)) {
          downloadedTwitterPostIds = new Set(response.postIds);
          syncTwitterButtonStates();
        }
      });
    }

    chrome.storage?.onChanged?.addListener((changes, areaName) => {
      if (areaName !== "local") return;
      if (changes[SETTINGS_STORAGE_KEY]?.newValue) {
        settings = changes[SETTINGS_STORAGE_KEY].newValue;
        floatingDismissedForSession = false;
        scanAndInject();
      }
      if (changes[DOWNLOADED_MEDIA_STORAGE_KEY]?.newValue) {
        const nextKeys = changes[DOWNLOADED_MEDIA_STORAGE_KEY].newValue;
        if (Array.isArray(nextKeys)) {
          downloadedMediaKeys = new Set(nextKeys);
          syncInlineButtonStates();
        }
      }
      if (changes[TWITTER_DOWNLOADED_STORAGE_KEY]?.newValue) {
        const nextIds = changes[TWITTER_DOWNLOADED_STORAGE_KEY].newValue;
        if (Array.isArray(nextIds)) {
          downloadedTwitterPostIds = new Set(nextIds);
          syncTwitterButtonStates();
        }
      }
    });

    const observer = new MutationObserver(() => {
      handleUrlChange();
      scheduleScan(220);
    });
    if (document.documentElement) {
      observer.observe(document.documentElement, {
        childList: true,
        subtree: true,
      });
    }

    window.addEventListener("popstate", handleUrlChange);
    window.addEventListener("hashchange", handleUrlChange);
    window.addEventListener("resize", () => scheduleScan(160));
    window.addEventListener("yt-navigate-finish", () => {
      lastHref = "";
      handleUrlChange();
    });
    window.addEventListener("yt-page-data-updated", () => {
      scheduleScan(180);
    });

    const initialSite = Adapters.detectSite(location.href);
    if (initialSite === "twitter" || initialSite === "youtube") {
      setInterval(() => {
        if (!document.hidden) {
          handleUrlChange();
          if (
            initialSite === "twitter" ||
            location.pathname === "/watch" ||
            location.pathname.startsWith("/shorts/")
          ) {
            scanAndInject();
          }
        }
      }, 2000);
    }
  }

  loadSettingsAndStart();
})();
