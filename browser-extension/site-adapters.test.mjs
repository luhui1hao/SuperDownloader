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
      this.style = { cssText: '', setProperty() {} };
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
    addEventListener() {}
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
        const m = rest.match(/^\[([a-zA-Z0-9_-]+)(?:="([^"]*)")?\]/);
        if (!m) return false;
        if (m[2] !== undefined) {
          if (el.getAttribute(m[1]) !== m[2]) return false;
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

function runContentScriptInMiniDom(miniDom) {
  const { doc, parsedUrl } = miniDom;
  const adaptersSource = fs.readFileSync(new URL('./site-adapters.js', import.meta.url), 'utf8');
  const contentSource = fs.readFileSync(new URL('./content.js', import.meta.url), 'utf8');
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
    setTimeout: () => 0,
    clearTimeout() {},
    setInterval: () => 0,
    chrome: {
      runtime: {
        lastError: null,
        sendMessage: (msg, cb) => {
          if (msg.type === 'getSettings' && cb) {
            cb({ ok: true, settings: { enabled: true, fallbackEnabled: true, clickMode: 'quick', disabledHosts: [] } });
          }
        },
        onMessage: { addListener() {} },
      },
      storage: { onChanged: { addListener() {} } },
    },
    console,
  });
  context.globalThis = context;
  vm.runInContext(adaptersSource, context);
  vm.runInContext(contentSource, context);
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
});
