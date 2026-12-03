(function initSuperDownloaderContent() {
  "use strict";

  const Adapters = globalThis.SuperDownloaderAdapters;
  if (!Adapters) return;

  const SVG_NS = "http://www.w3.org/2000/svg";
  const SETTINGS_STORAGE_KEY = "sd_extension_settings";
  const BUTTON_HOST_ATTR = "data-sd-button-host";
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

    if (kind === "loading") {
      svg.setAttribute("class", "sd-icon sd-spin");
      svg.setAttribute("stroke-width", "2.2");
      add("path", { d: "M21 12a9 9 0 1 1-6.219-8.56" });
    } else if (kind === "success") {
      svg.setAttribute("class", "sd-icon");
      svg.setAttribute("stroke-width", "2.4");
      add("polyline", { points: "20 6 9 17 4 12" });
    } else if (kind === "close") {
      svg.setAttribute("stroke-width", "2.4");
      add("line", { x1: "18", y1: "6", x2: "6", y2: "18" });
      add("line", { x1: "6", y1: "6", x2: "18", y2: "18" });
    } else {
      svg.setAttribute("class", "sd-icon");
      svg.setAttribute("stroke-width", "2.1");
      add("path", { d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" });
      add("polyline", { points: "7 10 12 15 17 10" });
      add("line", { x1: "12", y1: "15", x2: "12", y2: "3" });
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
      transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease, transform 120ms ease, opacity 140ms ease;
    }
    button:active { transform: scale(0.96); }
    button:disabled { opacity: 0.72; cursor: wait; }
    .sd-icon { width: 17px; height: 17px; flex-shrink: 0; display: block; }
    .sd-spin { animation: sd-spin 0.8s linear infinite; }
    @keyframes sd-spin { to { transform: rotate(360deg); } }

    /* YouTube watch bar pill */
    .v-youtube {
      height: 36px;
      padding: 0 14px;
      border-radius: 18px;
      font-size: 14px;
      font-weight: 500;
      margin-left: 8px;
      background: rgba(0, 0, 0, 0.05);
      color: #0f0f0f;
    }
    .v-youtube:hover { background: rgba(0, 0, 0, 0.1); }
    .v-youtube.dark {
      background: rgba(255, 255, 255, 0.1);
      color: #f1f1f1;
    }
    .v-youtube.dark:hover { background: rgba(255, 255, 255, 0.2); }

    /* YouTube Shorts circular rail button */
    .v-youtube-shorts {
      flex-direction: column;
      gap: 4px;
      margin-top: 12px;
      color: #0f0f0f;
      font-size: 12px;
      font-weight: 500;
    }
    .v-youtube-shorts .sd-circle {
      width: 48px;
      height: 48px;
      border-radius: 999px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      background: rgba(0, 0, 0, 0.06);
      transition: background-color 140ms ease;
    }
    .v-youtube-shorts:hover .sd-circle { background: rgba(0, 0, 0, 0.12); }
    .v-youtube-shorts.dark { color: #f1f1f1; }
    .v-youtube-shorts.dark .sd-circle { background: rgba(255, 255, 255, 0.12); }
    .v-youtube-shorts.dark:hover .sd-circle { background: rgba(255, 255, 255, 0.22); }
    .v-youtube-shorts .sd-icon { width: 22px; height: 22px; }

    /* Instagram action icon */
    .v-instagram {
      width: 36px;
      height: 36px;
      border-radius: 999px;
      color: #262626;
    }
    .v-instagram:hover { opacity: 0.65; }
    .v-instagram.dark { color: #f5f5f5; }
    .v-instagram .sd-icon { width: 22px; height: 22px; }

    /* X / Twitter tweet action icon */
    .v-twitter {
      width: 34px;
      height: 34px;
      border-radius: 999px;
      color: rgb(83, 100, 113);
    }
    .v-twitter:hover {
      color: rgb(29, 155, 240);
      background: rgba(29, 155, 240, 0.12);
    }
    .v-twitter.dark { color: rgb(113, 118, 123); }
    .v-twitter.dark:hover {
      color: rgb(29, 155, 240);
      background: rgba(29, 155, 240, 0.15);
    }
    .v-twitter .sd-icon { width: 18px; height: 18px; }

    /* Reddit pill button */
    .v-reddit {
      height: 30px;
      padding: 0 11px;
      border-radius: 999px;
      font-size: 12px;
      font-weight: 600;
      background: rgba(0, 0, 0, 0.06);
      color: #1c1c1c;
    }
    .v-reddit:hover { background: rgba(0, 0, 0, 0.12); }
    .v-reddit.dark {
      background: rgba(255, 255, 255, 0.1);
      color: #eef1f3;
    }
    .v-reddit.dark:hover { background: rgba(255, 255, 255, 0.18); }
    .v-reddit .sd-icon { width: 14px; height: 14px; }

    /* Douyin circular right rail button */
    .v-douyin {
      flex-direction: column;
      gap: 3px;
      color: rgba(255, 255, 255, 0.92);
      font-size: 12px;
      font-weight: 500;
      margin: 6px 0;
    }
    .v-douyin .sd-circle {
      width: 40px;
      height: 40px;
      border-radius: 999px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      background: rgba(255, 255, 255, 0.14);
      backdrop-filter: blur(8px);
    }
    .v-douyin:hover .sd-circle { background: rgba(254, 44, 85, 0.85); }
    .v-douyin .sd-icon { width: 20px; height: 20px; }

    /* Bilibili toolbar button */
    .v-bilibili {
      height: 32px;
      padding: 0 12px;
      border-radius: 6px;
      font-size: 13px;
      font-weight: 500;
      color: #61666d;
      margin-left: 8px;
      background: rgba(0, 174, 236, 0.08);
    }
    .v-bilibili:hover {
      color: #00aeec;
      background: rgba(0, 174, 236, 0.16);
    }
    .v-bilibili.dark {
      color: #d6dbe0;
      background: rgba(0, 174, 236, 0.16);
    }
    .v-bilibili.dark:hover {
      color: #3dc5f5;
      background: rgba(0, 174, 236, 0.25);
    }
    .v-bilibili .sd-icon { width: 16px; height: 16px; }

    /* Xiaohongshu interaction bar button */
    .v-xiaohongshu {
      height: 30px;
      padding: 0 10px;
      border-radius: 999px;
      font-size: 12px;
      font-weight: 500;
      color: #333333;
      background: rgba(255, 36, 66, 0.08);
      margin-left: 6px;
    }
    .v-xiaohongshu:hover {
      color: #ff2442;
      background: rgba(255, 36, 66, 0.15);
    }
    .v-xiaohongshu.dark {
      color: #f0f0f0;
      background: rgba(255, 36, 66, 0.2);
    }
    .v-xiaohongshu.dark:hover {
      color: #ff6b81;
      background: rgba(255, 36, 66, 0.3);
    }
    .v-xiaohongshu .sd-icon { width: 15px; height: 15px; }

    /* Status accents */
    button.is-success {
      color: #059669 !important;
    }
    button.dark.is-success, .v-douyin.is-success {
      color: #34d399 !important;
    }
  `;

  const TOAST_STYLES = `
    .toast {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      max-width: 320px;
      padding: 10px 14px;
      border-radius: 10px;
      font-size: 13px;
      line-height: 1.4;
      font-weight: 500;
      color: #ffffff;
      background: rgba(17, 24, 39, 0.94);
      box-shadow: 0 10px 28px rgba(0, 0, 0, 0.28);
      border: 1px solid rgba(255, 255, 255, 0.12);
      opacity: 0;
      transform: translateY(8px);
      transition: opacity 160ms ease, transform 160ms ease;
    }
    .toast.visible { opacity: 1; transform: translateY(0); }
    .toast.error { background: rgba(185, 28, 28, 0.95); }
  `;

  const FLOATING_STYLES = `
    .sd-fab-wrap {
      display: inline-flex;
      align-items: center;
      border-radius: 999px;
      background: rgba(17, 24, 39, 0.92);
      color: #ffffff;
      box-shadow: 0 8px 24px rgba(0, 0, 0, 0.25);
      border: 1px solid rgba(255, 255, 255, 0.14);
      backdrop-filter: blur(10px);
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      overflow: hidden;
      transition: transform 150ms ease, box-shadow 150ms ease;
    }
    .sd-fab-wrap:hover {
      transform: translateY(-1px);
      box-shadow: 0 12px 28px rgba(0, 0, 0, 0.32);
    }
    button {
      all: unset;
      box-sizing: border-box;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      user-select: none;
    }
    .sd-fab-main {
      gap: 7px;
      padding: 9px 13px 9px 14px;
      font-size: 13px;
      font-weight: 600;
      color: #ffffff;
    }
    .sd-fab-main:hover { background: rgba(59, 130, 246, 0.22); }
    .sd-fab-main:disabled { opacity: 0.7; cursor: wait; }
    .sd-fab-main.is-success { color: #34d399; }
    .sd-fab-close {
      width: 28px;
      height: 36px;
      border-left: 1px solid rgba(255, 255, 255, 0.12);
      color: rgba(255, 255, 255, 0.65);
    }
    .sd-fab-close:hover {
      color: #ffffff;
      background: rgba(255, 255, 255, 0.1);
    }
    .sd-fab-close svg { width: 13px; height: 13px; display: block; }
    .sd-icon { width: 16px; height: 16px; flex-shrink: 0; display: block; }
    .sd-spin { animation: sd-spin 0.8s linear infinite; }
    @keyframes sd-spin { to { transform: rotate(360deg); } }
  `;

  let settings = {
    enabled: true,
    fallbackEnabled: true,
    clickMode: "quick",
    disabledHosts: [],
  };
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

  function dispatchDownload(url, { source, title, forcePicker = false } = {}) {
    const usePicker = forcePicker || settings.clickMode === "picker";
    const payload = usePicker
      ? { type: "openInSuperDownloader", url, source }
      : { type: "quickDownload", url, title: title || document.title || "", source };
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

  function createInlineButton({
    variant,
    source,
    label = "",
    title = "一键后台下载（按住 Option/Alt 点击可选画质）",
    circular = false,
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

    const setVisual = (state) => {
      const iconNode = createSvgIcon(state);
      const text =
        state === "loading"
          ? label ? "下载中..." : ""
          : state === "success"
            ? label ? "已加入" : ""
            : label;
      btn.classList.toggle("is-success", state === "success");
      btn.disabled = state === "loading";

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
        textSpan.textContent = text;
        children.push(textSpan);
      }
      btn.replaceChildren(...children);
    };

    setVisual("idle");

    btn.addEventListener("click", async (event) => {
      event.preventDefault();
      event.stopPropagation();
      const targetUrl = resolveUrl();
      if (!targetUrl) {
        showToast("未识别到可解析的媒体链接", true);
        return;
      }
      const titleHint = typeof resolveTitle === "function" ? resolveTitle() : document.title;
      setVisual("loading");
      const result = await dispatchDownload(targetUrl, {
        source,
        title: titleHint,
        forcePicker: Boolean(event.altKey),
      });
      if (result.ok) {
        setVisual("success");
        showToast(result.message || "已加入后台下载队列");
        setTimeout(() => setVisual("idle"), 1800);
      } else {
        setVisual("idle");
        showToast(result.message || "发送失败，请检查桌面端连接", true);
      }
    });

    shadow.append(style, btn);
    return host;
  }

  function hasHostInside(container, variant) {
    return Boolean(container.querySelector(`[${BUTTON_HOST_ATTR}="${variant}"]`));
  }

  // --- Site 1: YouTube (Watch + Shorts) ---
  function injectYouTube() {
    const path = location.pathname;
    if (path === "/watch") {
      const containers = [
        document.querySelector("ytd-watch-metadata #actions #top-level-buttons-computed"),
        document.querySelector("#above-the-fold #actions #top-level-buttons-computed"),
        document.querySelector("#menu-container #top-level-buttons-computed"),
      ].filter(Boolean);
      const container = containers[0];
      if (container && !hasHostInside(container, "youtube")) {
        const btn = createInlineButton({
          variant: "youtube",
          source: "youtube",
          label: "下载",
          title: "使用 SuperDownloader 解析下载此视频",
          resolveUrl: () => Adapters.resolveYouTubeUrl(location.href),
        });
        container.appendChild(btn);
      }
    }

    if (path.startsWith("/shorts/")) {
      const activeReel =
        document.querySelector("ytd-reel-video-renderer[is-active]") ||
        document.querySelector("ytd-reel-video-renderer");
      const rail =
        activeReel?.querySelector("#actions") ||
        activeReel?.querySelector("reel-action-bar-view-model");
      if (rail && !hasHostInside(rail, "youtube-shorts")) {
        const btn = createInlineButton({
          variant: "youtube-shorts",
          source: "youtube-shorts",
          label: "下载",
          circular: true,
          title: "使用 SuperDownloader 解析下载此 Shorts",
          resolveUrl: () => Adapters.resolveYouTubeUrl(location.href),
        });
        rail.appendChild(btn);
      }
    }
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

  function injectInstagram() {
    const containers = Array.from(
      document.querySelectorAll('article, div[role="dialog"]')
    );
    for (const container of containers) {
      if (hasHostInside(container, "instagram")) continue;
      const saveSvg = container.querySelector(
        'svg[aria-label*="Save"], svg[aria-label*="Remove"], svg[aria-label*="保存"], svg[aria-label*="收藏"]'
      );
      const section = saveSvg?.closest("section") || container.querySelector("section");
      if (!section) continue;
      const actionBar =
        saveSvg?.closest("div")?.parentElement ||
        section.querySelector("div");
      if (!actionBar || hasHostInside(actionBar, "instagram")) continue;

      const btn = createInlineButton({
        variant: "instagram",
        source: "instagram",
        title: "使用 SuperDownloader 解析下载此内容",
        resolveUrl: () => {
          const href = findInstagramPermalink(container);
          const idx = detectInstagramCarouselIndex(container);
          return Adapters.resolveInstagramUrl(location.href, href, idx);
        },
      });
      actionBar.appendChild(btn);
    }
  }

  // --- Site 3: X / Twitter ---
  function findTweetActionBar(article) {
    const anchor = article.querySelector(
      '[data-testid="bookmark"], [data-testid="removeBookmark"], [data-testid="like"], [data-testid="unlike"], [data-testid="retweet"], [data-testid="unretweet"], [data-testid="reply"]'
    );
    const group = anchor?.closest('[role="group"]');
    if (group && article.contains(group)) return group;

    const groups = article.querySelectorAll('[role="group"]');
    return groups.length > 0 ? groups[groups.length - 1] : null;
  }

  function findTweetStatusHref(article) {
    const timeLink = article.querySelector("time")?.closest('a[href*="/status/"]');
    if (timeLink) return timeLink.getAttribute("href");
    const statusLink = article.querySelector('a[href*="/status/"]');
    if (statusLink) return statusLink.getAttribute("href");
    if (/\/status\/\d+/.test(location.pathname)) return location.pathname;
    return null;
  }

  function tweetHasDownloadableMedia(article, statusHref) {
    if (
      article.querySelector(
        '[data-testid="tweetPhoto"], [data-testid="videoPlayer"], [data-testid="videoComponent"], video, [data-testid="card.wrapper"], img[src*="pbs.twimg.com/media"], img[src*="pbs.twimg.com/ext_tw_video_thumb"], img[src*="pbs.twimg.com/amplify_video_thumb"], a[href*="/photo/"], a[href*="/video/"]'
      )
    ) {
      return true;
    }
    if (statusHref && /\/status\/\d+/.test(location.pathname)) {
      try {
        const normalized = new URL(statusHref, location.origin).pathname;
        return location.pathname.startsWith(normalized);
      } catch {
        return false;
      }
    }
    return false;
  }

  function injectTwitter() {
    const articles = document.querySelectorAll('article[data-testid="tweet"]');
    for (const article of articles) {
      const actionGroup = findTweetActionBar(article);
      if (!actionGroup || hasHostInside(actionGroup, "twitter")) continue;
      const statusHref = findTweetStatusHref(article);
      if (!statusHref || !tweetHasDownloadableMedia(article, statusHref)) continue;

      const btn = createInlineButton({
        variant: "twitter",
        source: "twitter",
        title: "一键后台下载此推文媒体（按住 Option/Alt 点击可选画质）",
        resolveUrl: () => Adapters.resolveTwitterUrl(location.href, statusHref),
        resolveTitle: () => {
          const text = article.querySelector('[data-testid="tweetText"]')?.textContent?.trim();
          const author = article.querySelector('[data-testid="User-Name"]')?.textContent?.split("·")[0]?.trim();
          return (text || author || document.title || "").slice(0, 120);
        },
      });
      actionGroup.appendChild(btn);
    }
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
        'div[data-testid="action-row"], .shreddit-post-container > div:last-child'
      );
      const target = shadowActionRow || post.querySelector('[slot="credit-bar"]') || post;
      if (!target || hasHostInside(target, "reddit") || hasHostInside(post, "reddit")) continue;

      const btn = createInlineButton({
        variant: "reddit",
        source: "reddit",
        label: "下载",
        title: "使用 SuperDownloader 解析下载此 Reddit 帖子",
        resolveUrl: () => Adapters.resolveRedditUrl(location.href, permalink),
      });
      if (target === post) {
        btn.style.margin = "6px 0 6px 12px";
      } else {
        btn.style.marginLeft = "8px";
      }
      target.appendChild(btn);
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
        dark: true,
        title: "使用 SuperDownloader 解析下载此抖音内容",
        resolveUrl: () => {
          const isNote = location.pathname.startsWith("/note/");
          return Adapters.resolveDouyinUrl(location.href, itemId, isNote);
        },
      });
      rail.appendChild(btn);
    }
  }

  // --- Site 6: Bilibili ---
  function injectBilibili() {
    if (!Adapters.isDedicatedDetailPage("bilibili", location.href)) return;
    const toolbar =
      document.querySelector("#arc_toolbar_report .video-toolbar-left-main") ||
      document.querySelector("#arc_toolbar_report .video-toolbar-left") ||
      document.querySelector(".video-toolbar-left") ||
      document.querySelector('[class*="mediainfo_mediaToolbar"]');
    if (!toolbar || hasHostInside(toolbar, "bilibili")) return;

    const btn = createInlineButton({
      variant: "bilibili",
      source: "bilibili",
      label: "SuperDownloader 下载",
      title: "使用 SuperDownloader 解析下载此 B站视频",
      resolveUrl: () => Adapters.resolveBilibiliUrl(location.href),
    });
    toolbar.appendChild(btn);
  }

  // --- Site 7: Xiaohongshu ---
  function injectXiaohongshu() {
    const bars = document.querySelectorAll(
      ".interact-container .buttons .left, .engage-bar-style .interactions .left, .engage-bar-style .buttons"
    );
    for (const bar of bars) {
      if (hasHostInside(bar, "xiaohongshu")) continue;
      const btn = createInlineButton({
        variant: "xiaohongshu",
        source: "xiaohongshu",
        label: "下载",
        title: "使用 SuperDownloader 解析下载此小红书笔记",
        resolveUrl: () => Adapters.resolveXiaohongshuUrl(location.href),
      });
      bar.appendChild(btn);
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
    if (document.getElementById(FLOATING_HOST_ID)) return;

    const host = document.createElement("div");
    host.id = FLOATING_HOST_ID;
    host.style.cssText =
      "position:fixed;right:20px;bottom:22px;z-index:2147483645;";
    const shadow = host.attachShadow({ mode: "open" });

    const style = document.createElement("style");
    style.textContent = FLOATING_STYLES;

    const wrap = document.createElement("div");
    wrap.className = "sd-fab-wrap";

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

    const setFabState = (state) => {
      const text =
        state === "loading" ? "发送中..." : state === "success" ? "已发送" : "下载";
      mainBtn.disabled = state === "loading";
      mainBtn.classList.toggle("is-success", state === "success");
      const labelEl = document.createElement("span");
      labelEl.className = "sd-fab-label";
      labelEl.textContent = text;
      mainBtn.replaceChildren(createSvgIcon(state), labelEl);
    };

    setFabState("idle");

    mainBtn.addEventListener("click", async (event) => {
      const currentSite = Adapters.detectSite(location.href);
      const targetUrl = Adapters.resolveCurrentPageUrl(currentSite, location.href);
      setFabState("loading");
      const result = await dispatchDownload(targetUrl, {
        source: `${currentSite}-floating`,
        title: document.title,
        forcePicker: Boolean(event.altKey),
      });
      if (result.ok) {
        setFabState("success");
        showToast(result.message || "已加入后台下载队列");
        setTimeout(() => setFabState("idle"), 1800);
      } else {
        setFabState("idle");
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
    } catch {
      // Keep fallback injection working if a site DOM shape changes.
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
  }

  function scheduleScan(delay = 180) {
    if (scanTimer) clearTimeout(scanTimer);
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
      scheduleScan(900);
    });

    chrome.storage?.onChanged?.addListener((changes, areaName) => {
      if (areaName !== "local" || !changes[SETTINGS_STORAGE_KEY]) return;
      const next = changes[SETTINGS_STORAGE_KEY].newValue;
      if (next) {
        settings = next;
        floatingDismissedForSession = false;
        scanAndInject();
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
    window.addEventListener("yt-navigate-finish", () => {
      lastHref = "";
      handleUrlChange();
    });
  }

  loadSettingsAndStart();
})();
