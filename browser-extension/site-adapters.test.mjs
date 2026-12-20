import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const source = fs.readFileSync(new URL('./site-adapters.js', import.meta.url), 'utf8');
const context = vm.createContext({ URL });
vm.runInContext(source, context);
const Adapters = context.SuperDownloaderAdapters;

test('detects all dedicated sites and known fallback media platforms', () => {
  assert.equal(Adapters.detectSite('https://www.youtube.com/watch?v=abc'), 'youtube');
  assert.equal(Adapters.detectSite('https://www.instagram.com/p/C12345/'), 'instagram');
  assert.equal(Adapters.detectSite('https://x.com/alice/status/12345'), 'twitter');
  assert.equal(Adapters.detectSite('https://www.reddit.com/r/videos/comments/abc/title/'), 'reddit');
  assert.equal(Adapters.detectSite('https://www.douyin.com/video/7123456789'), 'douyin');
  assert.equal(Adapters.detectSite('https://www.bilibili.com/video/BV1xx411c7mD'), 'bilibili');
  assert.equal(Adapters.detectSite('https://www.xiaohongshu.com/explore/65abc123'), 'xiaohongshu');
  assert.equal(Adapters.detectSite('https://www.tiktok.com/@user/video/123'), 'fallback-known');
  assert.equal(Adapters.detectSite('https://vimeo.com/123456'), 'fallback-known');
  assert.equal(Adapters.detectSite('https://example.com/page'), 'generic');
  assert.equal(Adapters.detectSite('chrome://extensions/'), 'unsupported');
});

test('resolves canonical URLs per platform while preserving essential parameters', () => {
  assert.equal(
    Adapters.resolveYouTubeUrl('https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL123&pp=ygU'),
    'https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL123'
  );
  assert.equal(
    Adapters.resolveYouTubeUrl('https://www.youtube.com/shorts/abcDEF123?feature=share'),
    'https://www.youtube.com/shorts/abcDEF123'
  );
  assert.equal(
    Adapters.resolveInstagramUrl('https://www.instagram.com/', '/p/Cx12345/', 3),
    'https://www.instagram.com/p/Cx12345/?img_index=3'
  );
  assert.equal(
    Adapters.resolveTwitterUrl('https://x.com/home', '/alice/status/9876543210/photo/1'),
    'https://x.com/alice/status/9876543210'
  );
  assert.equal(
    Adapters.resolveRedditUrl('https://www.reddit.com/', '/r/aww/comments/xyz123/cute_cat/'),
    'https://www.reddit.com/r/aww/comments/xyz123/cute_cat/'
  );
  assert.equal(
    Adapters.resolveDouyinUrl('https://www.douyin.com/discover?modal_id=7333444555666'),
    'https://www.douyin.com/video/7333444555666'
  );
  assert.equal(
    Adapters.resolveBilibiliUrl('https://www.bilibili.com/video/BV1xx411c7mD/?p=2&spm_id_from=333'),
    'https://www.bilibili.com/video/BV1xx411c7mD/?p=2'
  );
  assert.equal(
    Adapters.resolveXiaohongshuUrl('https://www.xiaohongshu.com/explore/65abc?xsec_token=tok123&extra=1'),
    'https://www.xiaohongshu.com/explore/65abc?xsec_token=tok123'
  );
});

test('controls universal fallback floating button visibility accurately', () => {
  assert.equal(
    Adapters.shouldShowFallbackButton({
      site: 'fallback-known',
      href: 'https://www.tiktok.com/@a/video/1',
      hasMediaElement: false,
      inlineButtonCount: 0,
      fallbackEnabled: true,
    }),
    true
  );
  assert.equal(
    Adapters.shouldShowFallbackButton({
      site: 'generic',
      href: 'https://example.com/article',
      hasMediaElement: false,
      inlineButtonCount: 0,
      fallbackEnabled: true,
    }),
    false
  );
  assert.equal(
    Adapters.shouldShowFallbackButton({
      site: 'generic',
      href: 'https://example.com/player',
      hasMediaElement: true,
      inlineButtonCount: 0,
      fallbackEnabled: true,
    }),
    true
  );
  assert.equal(
    Adapters.shouldShowFallbackButton({
      site: 'youtube',
      href: 'https://www.youtube.com/watch?v=abc',
      hasMediaElement: true,
      inlineButtonCount: 1,
      fallbackEnabled: true,
    }),
    false
  );
  assert.equal(
    Adapters.shouldShowFallbackButton({
      site: 'youtube',
      href: 'https://www.youtube.com/watch?v=abc',
      hasMediaElement: true,
      inlineButtonCount: 0,
      fallbackEnabled: false,
    }),
    true
  );
});

test('content.js avoids innerHTML so Trusted Types sites like X and YouTube never throw', () => {
  const contentSource = fs.readFileSync(new URL('./content.js', import.meta.url), 'utf8');
  assert.equal(/\.(innerHTML|outerHTML)\s*=/.test(contentSource), false);
  assert.equal(/insertAdjacentHTML\s*\(/.test(contentSource), false);
  // Syntax check content.js parses cleanly and supports new XDS engagement-action selectors.
  new vm.Script(contentSource, { filename: 'content.js' });
  assert.match(contentSource, /data-engagement-action="share"/);
  assert.match(contentSource, /data-slot="embedded-tweet-frame"/);
  assert.match(contentSource, /node\.shadowRoot/);
  // Timeline tweet cards are wrapped in <div role="link" tabindex="0"> around <article>;
  // injectTwitter must only skip embedded quote frames, never outer timeline card wrappers.
  assert.equal(/article\.closest\(TWITTER_QUOTED_SELECTOR\)/.test(contentSource), false);
});

test('parses X status URLs and normalizes original-quality photo and GIF direct URLs', () => {
  assert.deepEqual(
    { ...Adapters.parseTwitterStatusUrl('https://x.com/home', '/alice_01/status/1890123456/photo/2') },
    {
      userId: 'alice_01',
      postId: '1890123456',
      canonicalUrl: 'https://x.com/alice_01/status/1890123456',
    }
  );
  assert.deepEqual(
    { ...Adapters.parseTwitterStatusUrl('https://twitter.com/i/web/status/999', null) },
    {
      userId: 'x',
      postId: '999',
      canonicalUrl: 'https://x.com/i/web/status/999',
    }
  );
  assert.equal(Adapters.parseTwitterStatusUrl('https://example.com/alice/status/123', null), null);

  const photoQuery = Adapters.normalizeTwitterImageUrl(
    'https://pbs.twimg.com/media/AbC123?format=png&name=small'
  );
  assert.equal(photoQuery.url, 'https://pbs.twimg.com/media/AbC123?format=png&name=orig');
  assert.equal(photoQuery.ext, 'png');
  assert.equal(photoQuery.mediaType, 'image');

  const photoLegacy = Adapters.normalizeTwitterImageUrl(
    'https://pbs.twimg.com/media/XyZ789.jpeg:large'
  );
  assert.equal(photoLegacy.url, 'https://pbs.twimg.com/media/XyZ789.jpeg?name=orig');
  assert.equal(photoLegacy.ext, 'jpg');

  assert.equal(
    Adapters.normalizeTwitterImageUrl('https://evil.example/media/AbC123?format=jpg&name=small'),
    null
  );

  const gifFromThumb = Adapters.normalizeTwitterGifUrl(
    'https://pbs.twimg.com/tweet_video_thumb/Gf12345.jpg?format=jpg&name=small'
  );
  assert.equal(gifFromThumb.url, 'https://video.twimg.com/tweet_video/Gf12345.mp4');
  assert.equal(gifFromThumb.ext, 'mp4');
  assert.equal(gifFromThumb.mediaType, 'gif');

  const gifFromVideo = Adapters.normalizeTwitterGifUrl(
    'https://video.twimg.com/tweet_video/Gf12345.mp4?tag=1'
  );
  assert.equal(gifFromVideo.url, 'https://video.twimg.com/tweet_video/Gf12345.mp4');
  assert.equal(gifFromVideo.key, gifFromThumb.key);

  assert.equal(
    Adapters.buildTwitterDirectFilename({
      userId: 'alice_01',
      postId: '1890123456',
      mediaType: 'image',
      index: 2,
      ext: 'png',
    }),
    'alice_01-1890123456-img2.png'
  );
  assert.equal(
    Adapters.buildTwitterDirectFilename({
      userId: 'alice_01',
      postId: '1890123456',
      mediaType: 'gif',
      index: 1,
      ext: 'mp4',
    }),
    'alice_01-1890123456-gif1.mp4'
  );
});

function createMiniDom({ href, dark = true }) {
  class MiniElement {
    constructor(tagName, attrs = {}) {
      this.nodeType = 1;
      this.tagName = tagName.toUpperCase();
      this.attrs = new Map();
      this.children = [];
      this.parentElement = null;
      this.shadowRoot = null;
      this.hidden = false;
      const cssProps = new Map();
      let cssTextValue = '';
      this.style = {
        get cssText() { return cssTextValue; },
        set cssText(v) { cssTextValue = String(v); cssProps.clear(); },
        setProperty(name, value) { cssProps.set(name, String(value)); },
        getPropertyValue(name) { return cssProps.get(name) || ''; },
      };
      this._rect = { left: 0, top: 0, width: 48, height: 48, right: 48, bottom: 48 };
      this._computedStyle = { display: 'flex', visibility: 'visible', opacity: '1', color: dark ? 'rgb(241, 241, 241)' : 'rgb(15, 15, 15)', backgroundColor: dark ? 'rgb(15, 15, 15)' : 'rgb(255, 255, 255)' };
      this.classList = {
        _set: new Set(),
        add(...names) { names.forEach((n) => this._set.add(n)); },
        remove(...names) { names.forEach((n) => this._set.delete(n)); },
        toggle(name, force) {
          if (force === undefined) {
            if (this._set.has(name)) { this._set.delete(name); return false; }
            this._set.add(name); return true;
          }
          if (force) this._set.add(name); else this._set.delete(name);
          return Boolean(force);
        },
        contains(name) { return this._set.has(name); },
      };
      for (const [k, v] of Object.entries(attrs)) {
        this.setAttribute(k, v);
      }
    }
    get id() { return this.attrs.get('id') || ''; }
    set id(v) { this.attrs.set('id', String(v)); }
    get className() { return Array.from(this.classList._set).join(' '); }
    set className(v) {
      this.classList._set = new Set(String(v).split(/\s+/).filter(Boolean));
    }
    get isConnected() {
      let cur = this;
      while (cur) {
        if (cur === doc.documentElement) return true;
        cur = cur.parentElement;
      }
      return false;
    }
    get nextElementSibling() {
      if (!this.parentElement) return null;
      const idx = this.parentElement.children.indexOf(this);
      return idx >= 0 ? this.parentElement.children[idx + 1] || null : null;
    }
    setAttribute(name, value) {
      if (name === 'class') this.className = value;
      else this.attrs.set(name, String(value));
    }
    getAttribute(name) {
      return name === 'class' ? this.className : (this.attrs.has(name) ? this.attrs.get(name) : null);
    }
    hasAttribute(name) { return this.attrs.has(name); }
    appendChild(child) {
      if (child.parentElement) child.remove();
      child.parentElement = this;
      this.children.push(child);
      return child;
    }
    insertBefore(child, ref) {
      if (!ref) return this.appendChild(child);
      if (child.parentElement) child.remove();
      const idx = this.children.indexOf(ref);
      if (idx === -1) return this.appendChild(child);
      child.parentElement = this;
      this.children.splice(idx, 0, child);
      return child;
    }
    append(...nodes) { nodes.forEach((n) => this.appendChild(n)); }
    replaceChildren(...nodes) {
      this.children.forEach((c) => { c.parentElement = null; });
      this.children = [];
      nodes.forEach((n) => this.appendChild(n));
    }
    remove() {
      if (!this.parentElement) return;
      const idx = this.parentElement.children.indexOf(this);
      if (idx >= 0) this.parentElement.children.splice(idx, 1);
      this.parentElement = null;
    }
    contains(other) {
      let cur = other;
      while (cur) {
        if (cur === this) return true;
        cur = cur.parentElement;
      }
      return false;
    }
    attachShadow() {
      this.shadowRoot = new MiniElement('shadow-root');
      return this.shadowRoot;
    }
    addEventListener(type, fn) {
      if (!this._listeners) this._listeners = new Map();
      const list = this._listeners.get(type) || [];
      list.push(fn);
      this._listeners.set(type, list);
    }
    async dispatchEvent(type, event = {}) {
      const list = this._listeners?.get(type) || [];
      for (const fn of list) {
        await fn({ preventDefault() {}, stopPropagation() {}, ...event });
      }
    }
    getBoundingClientRect() { return this._rect; }
    matches(selectorList) {
      return selectorList.split(',').some((raw) => matchCompoundChain(this, raw.trim()));
    }
    closest(selectorList) {
      let cur = this;
      while (cur) {
        if (cur.matches(selectorList)) return cur;
        cur = cur.parentElement;
      }
      return null;
    }
    querySelectorAll(selectorList) {
      const out = [];
      const walk = (node) => {
        for (const child of node.children) {
          if (child.matches(selectorList)) out.push(child);
          walk(child);
        }
      };
      walk(this);
      return out;
    }
    querySelector(selectorList) {
      return this.querySelectorAll(selectorList)[0] || null;
    }
  }

  function matchSimple(el, sel) {
    let rest = sel;
    const tagMatch = rest.match(/^[a-zA-Z0-9_-]+/);
    if (tagMatch) {
      if (el.tagName !== tagMatch[0].toUpperCase()) return false;
      rest = rest.slice(tagMatch[0].length);
    }
    while (rest.length > 0) {
      if (rest[0] === '#') {
        const m = rest.match(/^#([a-zA-Z0-9_-]+)/);
        if (!m || el.id !== m[1]) return false;
        rest = rest.slice(m[0].length);
      } else if (rest[0] === '.') {
        const m = rest.match(/^\.([a-zA-Z0-9_-]+)/);
        if (!m || !el.classList.contains(m[1])) return false;
        rest = rest.slice(m[0].length);
      } else if (rest[0] === '[') {
        const m = rest.match(/^\[([a-zA-Z0-9_-]+)(?:(\*?=)"([^"]*)")?\]/);
        if (!m) return false;
        if (m[2] === '=') {
          if (el.getAttribute(m[1]) !== m[3]) return false;
        } else if (m[2] === '*=') {
          const val = el.getAttribute(m[1]);
          if (!val || !val.includes(m[3])) return false;
        } else if (!el.hasAttribute(m[1])) {
          return false;
        }
        rest = rest.slice(m[0].length);
      } else {
        return false;
      }
    }
    return true;
  }

  function matchCompoundChain(el, selector) {
    const parts = selector.split(/\s+/).filter(Boolean);
    if (parts.length === 0) return false;
    if (!matchSimple(el, parts[parts.length - 1])) return false;
    let cur = el.parentElement;
    for (let i = parts.length - 2; i >= 0; i -= 1) {
      let matched = false;
      while (cur) {
        if (matchSimple(cur, parts[i])) {
          matched = true;
          cur = cur.parentElement;
          break;
        }
        cur = cur.parentElement;
      }
      if (!matched) return false;
    }
    return true;
  }

  const parsedUrl = new URL(href);
  const doc = {
    documentElement: null,
    body: null,
    title: 'Shorts Test',
    hidden: false,
    createElement: (tag) => new MiniElement(tag),
    createElementNS: (_ns, tag) => new MiniElement(tag),
    querySelector: (s) => doc.documentElement.querySelector(s),
    querySelectorAll: (s) => doc.documentElement.querySelectorAll(s),
    getElementById: (id) => doc.documentElement.querySelector(`#${id}`),
  };
  doc.documentElement = new MiniElement('html', dark ? { dark: '' } : {});
  doc.documentElement.clientHeight = 900;
  doc.documentElement.clientWidth = 1280;
  doc.body = new MiniElement('body');
  doc.documentElement.appendChild(doc.body);

  return { MiniElement, doc, parsedUrl };
}

function runContentScriptInMiniDom(miniDom, options = {}) {
  const { doc, parsedUrl } = miniDom;
  const adaptersSource = fs.readFileSync(new URL('./site-adapters.js', import.meta.url), 'utf8');
  const contentSource = fs.readFileSync(new URL('./content.js', import.meta.url), 'utf8');
  const pendingTimers = [];
  let storageChangeListener = null;
  const context = vm.createContext({
    URL,
    document: doc,
    location: {
      href: parsedUrl.href,
      hostname: parsedUrl.hostname,
      pathname: parsedUrl.pathname,
      origin: parsedUrl.origin,
      search: parsedUrl.search,
    },
    window: {
      innerHeight: 900,
      innerWidth: 1280,
      addEventListener() {},
      matchMedia: () => ({ matches: false }),
    },
    getComputedStyle: (el) => el._computedStyle,
    MutationObserver: class { observe() {} },
    setTimeout: (fn, delay) => {
      const id = pendingTimers.length + 1;
      pendingTimers.push({ id, fn, delay, cleared: false });
      return id;
    },
    clearTimeout(id) {
      const entry = pendingTimers.find((t) => t.id === id);
      if (entry) entry.cleared = true;
    },
    setInterval: () => 0,
    chrome: {
      runtime: {
        lastError: null,
        sendMessage: (msg, cb) => {
          if (msg.type === 'getSettings' && cb) {
            cb({ ok: true, settings: { enabled: true, fallbackEnabled: true, clickMode: 'quick', disabledHosts: [] } });
            return;
          }
          if (msg.type === 'getDownloadedMediaKeys' && cb) {
            cb({ ok: true, keys: options.downloadedKeys || [] });
            return;
          }
          if (msg.type === 'quickDownload' && cb) {
            cb(options.quickDownloadResponse || { ok: true, message: '已加入后台下载队列' });
          }
        },
        onMessage: { addListener() {} },
      },
      storage: {
        onChanged: {
          addListener(fn) { storageChangeListener = fn; },
        },
      },
    },
    console,
  });
  context.globalThis = context;
  vm.runInContext(adaptersSource, context);
  vm.runInContext(contentSource, context);
  context.__flushTimers = () => {
    const batch = pendingTimers.splice(0, pendingTimers.length);
    for (const timer of batch) {
      if (!timer.cleared && typeof timer.fn === 'function') timer.fn();
    }
  };
  context.__emitStorageChange = (changes) => {
    if (storageChangeListener) storageChangeListener(changes, 'local');
  };
  return context;
}

test('YouTube Shorts injects circular download button into vertical reel-action-bar-view-model above pivot button and hides floating fallback', () => {
  const miniDom = createMiniDom({ href: 'https://www.youtube.com/shorts/LuOFdFVjpdU', dark: true });
  const { MiniElement, doc } = miniDom;

  const ytdShorts = new MiniElement('ytd-shorts');
  ytdShorts._rect = { left: 0, top: 64, width: 1280, height: 804, right: 1280, bottom: 868 };
  const renderer = new MiniElement('ytd-reel-video-renderer', { id: 'reel-video-renderer', 'extract-action-bar': '' });
  renderer._rect = { left: 400, top: 64, width: 452, height: 804, right: 852, bottom: 868 };

  // Include a hidden legacy #actions element to ensure it is NOT mistakenly chosen.
  const hiddenActions = new MiniElement('div', { id: 'actions' });
  hiddenActions._rect = { left: 0, top: 0, width: 0, height: 0, right: 0, bottom: 0 };
  hiddenActions._computedStyle.display = 'none';
  renderer.appendChild(hiddenActions);

  // Place reel-action-bar-view-model outside ytd-reel-video-renderer (extracted layout) without [is-active].
  const actionsWrap = new MiniElement('div', { class: 'ytReelPlayerOverlayViewModelActionsContainer' });
  actionsWrap._rect = { left: 854, top: 64, width: 72, height: 804, right: 926, bottom: 868 };
  const actionBar = new MiniElement('reel-action-bar-view-model');
  actionBar._rect = { left: 866, top: 430, width: 48, height: 438, right: 914, bottom: 868 };

  const likeEl = new MiniElement('like-button-view-model');
  const shareEl = new MiniElement('button-view-model');
  shareEl.appendChild(new MiniElement('button'));
  const pivotEl = new MiniElement('pivot-button-view-model');
  actionBar.append(likeEl, shareEl, pivotEl);
  actionsWrap.appendChild(actionBar);
  ytdShorts.append(renderer, actionsWrap);
  doc.body.appendChild(ytdShorts);

  runContentScriptInMiniDom(miniDom);

  const injected = actionBar.querySelector('[data-sd-button-host="youtube-shorts"]');
  assert.ok(injected, 'download button should be injected into reel-action-bar-view-model');
  assert.equal(injected.nextElementSibling, pivotEl, 'download button should sit directly above pivot-button-view-model');
  assert.equal(hiddenActions.children.length, 0, 'hidden legacy #actions must not receive button');
  assert.equal(doc.getElementById('sd-ext-floating-host'), null, 'bottom-right floating fallback must not appear when inline rail button mounts');
});

test('YouTube Shorts falls back to parent column of visible like-button-view-model when action bar tag changes', () => {
  const miniDom = createMiniDom({ href: 'https://www.youtube.com/shorts/wB9iKtLxayw', dark: true });
  const { MiniElement, doc } = miniDom;

  const ytdShorts = new MiniElement('ytd-shorts');
  ytdShorts._rect = { left: 0, top: 64, width: 1280, height: 804, right: 1280, bottom: 868 };
  const customColumn = new MiniElement('yt-shorts-new-action-rail');
  customColumn._rect = { left: 866, top: 430, width: 48, height: 400, right: 914, bottom: 830 };
  const likeEl = new MiniElement('like-button-view-model');
  const shareEl = new MiniElement('button-view-model');
  const pivotEl = new MiniElement('pivot-button-view-model');
  customColumn.append(likeEl, shareEl, pivotEl);

  // Comment panel also has a like button and must be ignored.
  const commentPanel = new MiniElement('div', { id: 'shorts-panel-container' });
  const commentActions = new MiniElement('div');
  commentActions._rect = { left: 950, top: 300, width: 200, height: 32, right: 1150, bottom: 332 };
  commentActions.append(new MiniElement('like-button-view-model'), new MiniElement('button'));
  commentPanel.appendChild(commentActions);

  ytdShorts.append(customColumn, commentPanel);
  doc.body.appendChild(ytdShorts);

  runContentScriptInMiniDom(miniDom);

  const injected = customColumn.querySelector('[data-sd-button-host="youtube-shorts"]');
  assert.ok(injected, 'download button should mount in vertical column containing like-button-view-model');
  assert.equal(injected.nextElementSibling, pivotEl);
  assert.equal(commentActions.querySelector('[data-sd-button-host="youtube-shorts"]'), null);
  assert.equal(doc.getElementById('sd-ext-floating-host'), null);
  assert.equal(injected.style.getPropertyValue('--sd-yts-size'), '48px');
});

test('YouTube Watch places download pill at the far right of ytd-menu-renderer and uses distinctive double-chevron icon', () => {
  const miniDom = createMiniDom({ href: 'https://www.youtube.com/watch?v=HA1YJSt3fFs', dark: true });
  const { MiniElement, doc } = miniDom;

  const meta = new MiniElement('ytd-watch-metadata');
  const actions = new MiniElement('div', { id: 'actions' });
  const menuRenderer = new MiniElement('ytd-menu-renderer');
  menuRenderer._computedStyle.columnGap = '8px';

  const topButtons = new MiniElement('div', { id: 'top-level-buttons-computed' });
  const likeWrap = new MiniElement('segmented-like-dislike-button-view-model');
  const shareWrap = new MiniElement('yt-button-view-model');
  const shareBtn = new MiniElement('button', { 'aria-label': '分享' });
  shareBtn._rect = { left: 0, top: 0, width: 88, height: 36, right: 88, bottom: 36 };
  shareBtn._computedStyle.color = 'rgb(241, 241, 241)';
  shareBtn._computedStyle.backgroundColor = 'rgba(255, 255, 255, 0.1)';
  shareBtn._computedStyle.height = '36px';
  shareBtn._computedStyle.borderRadius = '18px';
  shareWrap.appendChild(shareBtn);
  topButtons.append(likeWrap, shareWrap);

  const flexibleButtons = new MiniElement('div', { id: 'flexible-item-buttons' });
  const saveWrap = new MiniElement('yt-button-view-model');
  saveWrap.appendChild(new MiniElement('button', { 'aria-label': '保存' }));
  const nativeDownloadWrap = new MiniElement('ytd-download-button-renderer');
  nativeDownloadWrap.appendChild(new MiniElement('button', { 'aria-label': '下载' }));
  flexibleButtons.append(saveWrap, nativeDownloadWrap);

  const moreBtnShape = new MiniElement('yt-button-shape', { id: 'button-shape' });
  moreBtnShape.appendChild(new MiniElement('button', { 'aria-label': '更多操作' }));

  menuRenderer.append(topButtons, flexibleButtons, moreBtnShape);
  actions.appendChild(menuRenderer);
  meta.appendChild(actions);
  doc.body.appendChild(meta);

  runContentScriptInMiniDom(miniDom);

  const injected = menuRenderer.querySelector('[data-sd-button-host="youtube"]');
  assert.ok(injected, 'download button should mount inside ytd-menu-renderer');
  assert.equal(injected.parentElement, menuRenderer, 'download button should be a direct child of ytd-menu-renderer');
  assert.equal(moreBtnShape.nextElementSibling, injected, 'download button should sit at the far right after the More (...) button');
  assert.equal(injected.nextElementSibling, null, 'download button should be the rightmost element in the action bar');
  assert.equal(injected.style.getPropertyValue('--sd-yt-gap'), '0px');
  assert.equal(injected.style.getPropertyValue('--sd-yt-height'), '36px');
  assert.equal(injected.style.getPropertyValue('--sd-yt-bg'), 'rgba(255, 255, 255, 0.1)');
  assert.equal(
    injected.style.getPropertyValue('--sd-yt-align-self'),
    'flex-start',
    'ytd-menu-renderer stretches flex items to buttonHeight + 8px; host must stay top-aligned'
  );
  const shadowStyle = injected.shadowRoot.querySelector('style')?.textContent || '';
  assert.match(shadowStyle, /:host\(\[data-sd-button-host="youtube"\]\)\s*\{[^}]*align-self:\s*var\(--sd-yt-align-self,\s*flex-start\)/);
  assert.match(shadowStyle, /:host\(\[data-sd-button-host="youtube"\]\)\s*\{[^}]*height:\s*var\(--sd-yt-height,\s*36px\)/);
  const shadowBtn = injected.shadowRoot.querySelector('button');
  assert.equal(shadowBtn.classList.contains('is-icon-only'), false);
  const svgIcon = shadowBtn.querySelector('svg');
  assert.equal(svgIcon?.getAttribute('data-sd-icon'), 'youtube-double-chevron', 'YouTube watch button should use distinctive double-chevron icon');
  assert.equal(doc.getElementById('sd-ext-floating-host'), null);
});

test('YouTube Watch switches to 36x36 icon-only circle at the far right with 8px gap when native buttons are circular', () => {
  const miniDom = createMiniDom({ href: 'https://www.youtube.com/watch?v=HA1YJSt3fFs', dark: true });
  const { MiniElement, doc } = miniDom;

  const meta = new MiniElement('ytd-watch-metadata');
  const actions = new MiniElement('div', { id: 'actions' });
  const menuRenderer = new MiniElement('ytd-menu-renderer');

  const topButtons = new MiniElement('div', { id: 'top-level-buttons-computed' });
  const likeWrap = new MiniElement('segmented-like-dislike-button-view-model');
  const shareWrap = new MiniElement('yt-button-view-model');
  shareWrap._computedStyle.marginLeft = '8px';
  const shareBtn = new MiniElement('button', { 'aria-label': '分享' });
  shareBtn._rect = { left: 0, top: 0, width: 36, height: 36, right: 36, bottom: 36 };
  shareBtn._computedStyle.color = 'rgb(241, 241, 241)';
  shareBtn._computedStyle.backgroundColor = 'rgba(255, 255, 255, 0.1)';
  shareBtn._computedStyle.height = '36px';
  shareWrap.appendChild(shareBtn);
  topButtons.append(likeWrap, shareWrap);

  const flexibleButtons = new MiniElement('div', { id: 'flexible-item-buttons' });
  flexibleButtons._computedStyle.marginLeft = '0px';
  const saveWrap = new MiniElement('yt-button-view-model');
  saveWrap.appendChild(new MiniElement('button', { 'aria-label': '保存' }));
  flexibleButtons.append(saveWrap);

  const moreBtnShape = new MiniElement('yt-button-shape', { id: 'button-shape' });
  moreBtnShape._computedStyle.marginLeft = '8px';
  moreBtnShape.appendChild(new MiniElement('button', { 'aria-label': '更多操作' }));

  menuRenderer.append(topButtons, flexibleButtons, moreBtnShape);
  actions.appendChild(menuRenderer);
  meta.appendChild(actions);
  doc.body.appendChild(meta);

  runContentScriptInMiniDom(miniDom);

  const injected = menuRenderer.querySelector('[data-sd-button-host="youtube"]');
  assert.ok(injected);
  assert.equal(moreBtnShape.nextElementSibling, injected, 'circular download button should sit at the far right after More (...)');
  const shadowBtn = injected.shadowRoot.querySelector('button');
  assert.equal(shadowBtn.classList.contains('is-icon-only'), true, 'compact YouTube watch bar should render circular icon-only button');
  assert.equal(injected.style.getPropertyValue('--sd-yt-gap'), '8px', 'should sample 8px left margin from sibling buttons when container has no CSS gap');
});

test('YouTube Watch falls back to the rightmost position of #top-level-buttons-computed when ytd-menu-renderer is absent', () => {
  const miniDom = createMiniDom({ href: 'https://www.youtube.com/watch?v=HA1YJSt3fFs', dark: true });
  const { MiniElement, doc } = miniDom;

  const meta = new MiniElement('ytd-watch-metadata');
  const actions = new MiniElement('div', { id: 'actions' });
  const topButtons = new MiniElement('div', { id: 'top-level-buttons-computed' });
  topButtons._computedStyle.columnGap = '8px';

  const likeWrap = new MiniElement('segmented-like-dislike-button-view-model');
  const shareWrap = new MiniElement('yt-button-view-model');
  const shareBtn = new MiniElement('button', { 'aria-label': '分享' });
  shareBtn._rect = { left: 0, top: 0, width: 88, height: 36, right: 88, bottom: 36 };
  shareWrap.appendChild(shareBtn);
  const clipWrap = new MiniElement('yt-button-view-model');
  clipWrap.appendChild(new MiniElement('button', { 'aria-label': '剪辑' }));

  topButtons.append(likeWrap, shareWrap, clipWrap);
  actions.appendChild(topButtons);
  meta.appendChild(actions);
  doc.body.appendChild(meta);

  runContentScriptInMiniDom(miniDom);

  const injected = topButtons.querySelector('[data-sd-button-host="youtube"]');
  assert.ok(injected);
  assert.equal(clipWrap.nextElementSibling, injected, 'fallback button should mount at the far right after the last native button');
  assert.equal(injected.nextElementSibling, null);
  assert.equal(injected.style.getPropertyValue('--sd-yt-align-self'), 'center');
  assert.equal(injected.style.getPropertyValue('--sd-yt-height'), '36px');
});

test('Bilibili toolbar injects native 28px solid filled icon with short label and sampled typography', () => {
  const miniDom = createMiniDom({ href: 'https://www.bilibili.com/video/BV1xx411c7mD', dark: false });
  const { MiniElement, doc } = miniDom;

  const toolbarReport = new MiniElement('div', { id: 'arc_toolbar_report' });
  const leftMain = new MiniElement('div', { class: 'video-toolbar-left-main' });
  const likeItem = new MiniElement('div', { class: 'video-toolbar-left-item' });
  const likeSvg = new MiniElement('svg', { class: 'video-toolbar-item-icon' });
  likeSvg._rect = { left: 0, top: 0, width: 28, height: 28, right: 28, bottom: 28 };
  const likeText = new MiniElement('span', { class: 'video-toolbar-item-text' });
  likeText._computedStyle.color = 'rgb(97, 102, 109)';
  likeText._computedStyle.fontSize = '13px';
  likeText._computedStyle.fontWeight = '400';
  likeItem.append(likeSvg, likeText);
  leftMain.appendChild(likeItem);
  toolbarReport.appendChild(leftMain);
  doc.body.appendChild(toolbarReport);

  runContentScriptInMiniDom(miniDom);

  const injected = leftMain.querySelector('[data-sd-button-host="bilibili"]');
  assert.ok(injected, 'download button should mount in Bilibili video toolbar');
  const shadowBtn = injected.shadowRoot.querySelector('button');
  const svgIcon = shadowBtn.children.find((child) => child.tagName === 'SVG');
  const labelSpan = shadowBtn.children.find((child) => child.tagName === 'SPAN');
  assert.equal(svgIcon?.getAttribute('fill'), 'currentColor', 'Bilibili icon should be solid filled to match Like/Coin/Fav/Share');
  assert.equal(svgIcon?.getAttribute('stroke'), 'none');
  assert.equal(labelSpan?.textContent, '下载', 'Bilibili button should use concise native label instead of verbose branding');
  assert.equal(injected.style.getPropertyValue('--sd-bili-color'), 'rgb(97, 102, 109)');
  assert.equal(injected.style.getPropertyValue('--sd-bili-icon-size'), '28px');
  assert.equal(injected.style.getPropertyValue('--sd-bili-font-weight'), '400');
  assert.equal(doc.getElementById('sd-ext-floating-host'), null);
});

test('Instagram places download icon cleanly before Save button and samples native icon color', () => {
  const miniDom = createMiniDom({ href: 'https://www.instagram.com/p/Cx12345/', dark: false });
  const { MiniElement, doc } = miniDom;

  const article = new MiniElement('article');
  const section = new MiniElement('section');
  const rightSlot = new MiniElement('div');
  const saveBtn = new MiniElement('button');
  saveBtn._rect = { left: 0, top: 0, width: 40, height: 40, right: 40, bottom: 40 };
  const saveSvg = new MiniElement('svg', { 'aria-label': 'Save' });
  saveSvg._computedStyle.color = 'rgb(38, 38, 38)';
  saveBtn.appendChild(saveSvg);
  rightSlot.appendChild(saveBtn);
  section.appendChild(rightSlot);
  article.appendChild(section);
  doc.body.appendChild(article);

  runContentScriptInMiniDom(miniDom);

  const injected = rightSlot.querySelector('[data-sd-button-host="instagram"]');
  assert.ok(injected, 'download icon should mount beside Save');
  assert.equal(injected.nextElementSibling, saveBtn, 'download icon should sit directly before Save');
  assert.equal(injected.style.getPropertyValue('--sd-ig-color'), 'rgb(38, 38, 38)');
  assert.equal(injected.style.getPropertyValue('--sd-ig-size'), '40px');
});

test('normalizes canonical downloaded media keys across platforms while ignoring volatile query params', () => {
  assert.equal(
    Adapters.getDownloadedMediaKey('https://www.youtube.com/watch?v=HA1YJSt3fFs&list=PL123&t=42'),
    'youtube:HA1YJSt3fFs'
  );
  assert.equal(
    Adapters.getDownloadedMediaKey('https://youtu.be/HA1YJSt3fFs?si=xyz'),
    'youtube:HA1YJSt3fFs'
  );
  assert.equal(
    Adapters.getDownloadedMediaKey('https://www.youtube.com/shorts/LuOFdFVjpdU?feature=share'),
    'youtube:LuOFdFVjpdU'
  );
  assert.equal(
    Adapters.getDownloadedMediaKey('https://www.bilibili.com/video/BV1xx411c7mD/?p=1&spm_id_from=333'),
    'bilibili:BV1xx411c7mD'
  );
  assert.equal(
    Adapters.getDownloadedMediaKey('https://www.bilibili.com/video/BV1xx411c7mD/?p=3'),
    'bilibili:BV1xx411c7mD:p3'
  );
  assert.equal(
    Adapters.getDownloadedMediaKey('https://www.xiaohongshu.com/explore/65abc123?xsec_token=volatile123'),
    'xiaohongshu:65abc123'
  );
  assert.equal(
    Adapters.getDownloadedMediaKey('https://www.instagram.com/reel/Cx12345/?igsh=abc'),
    'instagram:Cx12345'
  );
  assert.equal(
    Adapters.getDownloadedMediaKey('https://www.douyin.com/discover?modal_id=7333444555666'),
    'douyin:7333444555666'
  );
  assert.equal(
    Adapters.getDownloadedMediaKey('https://www.reddit.com/r/aww/comments/Xyz123/cute_cat/'),
    'reddit:xyz123'
  );
});

test('YouTube Watch button restores persistent downloaded state on revisit and keeps completed state after download', async () => {
  const buildWatchDom = (href) => {
    const miniDom = createMiniDom({ href, dark: true });
    const { MiniElement, doc } = miniDom;
    const meta = new MiniElement('ytd-watch-metadata');
    const actions = new MiniElement('div', { id: 'actions' });
    const menuRenderer = new MiniElement('ytd-menu-renderer');
    const topButtons = new MiniElement('div', { id: 'top-level-buttons-computed' });
    const shareBtn = new MiniElement('button', { 'aria-label': '分享' });
    shareBtn._rect = { left: 0, top: 0, width: 36, height: 36, right: 36, bottom: 36 };
    shareBtn._computedStyle.height = '36px';
    topButtons.appendChild(shareBtn);
    menuRenderer.appendChild(topButtons);
    actions.appendChild(menuRenderer);
    meta.appendChild(actions);
    doc.body.appendChild(meta);
    return { miniDom, menuRenderer };
  };

  // 1. Revisit a previously downloaded video (even with different playlist/timestamp query params)
  const revisit = buildWatchDom('https://www.youtube.com/watch?v=HA1YJSt3fFs&list=PL999&t=25');
  runContentScriptInMiniDom(revisit.miniDom, { downloadedKeys: ['youtube:HA1YJSt3fFs'] });
  const revisitBtn = revisit.menuRenderer
    .querySelector('[data-sd-button-host="youtube"]')
    .shadowRoot.querySelector('button');
  assert.equal(revisitBtn.getAttribute('data-sd-state'), 'completed');
  assert.equal(revisitBtn.classList.contains('is-success'), true);
  assert.equal(revisitBtn.querySelector('.sd-label')?.textContent, '已下载');

  // 2. Fresh video transitions idle -> success -> completed (never reverts to idle after 1.8s)
  const fresh = buildWatchDom('https://www.youtube.com/watch?v=NewVideo987');
  const ctx = runContentScriptInMiniDom(fresh.miniDom, { downloadedKeys: [] });
  const freshBtn = fresh.menuRenderer
    .querySelector('[data-sd-button-host="youtube"]')
    .shadowRoot.querySelector('button');
  assert.equal(freshBtn.getAttribute('data-sd-state'), 'idle');
  assert.equal(freshBtn.classList.contains('is-success'), false);

  await freshBtn.dispatchEvent('click');
  assert.equal(freshBtn.getAttribute('data-sd-state'), 'success');
  assert.equal(freshBtn.classList.contains('is-success'), true);

  ctx.__flushTimers();
  assert.equal(freshBtn.getAttribute('data-sd-state'), 'completed');
  assert.equal(freshBtn.classList.contains('is-success'), true);
  assert.equal(freshBtn.querySelector('.sd-label')?.textContent, '已下载');
});
