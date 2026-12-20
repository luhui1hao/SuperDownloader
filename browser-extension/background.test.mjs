import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const source = fs.readFileSync(new URL('./background.js', import.meta.url), 'utf8');

function bridge(cookies, send = async () => ({ ok: true })) {
  const messages = [];
  const events = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });
  const chrome = {
    cookies: {
      getAll: async ({ domain }) => cookies(domain),
      onChanged: listener('cookieChanged'),
    },
    runtime: {
      sendNativeMessage: async (host, message) => {
        messages.push(message);
        return send(host, message);
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
    },
    tabs: { onActivated: listener('tabActivated') },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome });
  vm.runInContext(source, context);
  return { messages, events, sync: () => vm.runInContext('syncCookies()', context) };
}

const cookie = (domain, name, value = 'fixture-value') => ({
  domain, name, value, path: '/', storeId: '0', secure: true, hostOnly: false,
});

test('syncs the Reddit login cookie and clears its snapshot on logout', async () => {
  const manifest = JSON.parse(fs.readFileSync(new URL('./manifest.json', import.meta.url), 'utf8'));
  assert.ok(manifest.host_permissions.includes('https://*.reddit.com/*'));

  let loggedIn = true;
  const instance = bridge((domain) => {
    assert.ok(domain !== 'redd.it', 'the Reddit session belongs to reddit.com');
    return loggedIn && domain === 'reddit.com' ? [
      cookie('.reddit.com', 'reddit_session'),
      cookie('.reddit.com', 'loid'),
      cookie('.reddit.com.evil.example', 'reddit_session'),
    ] : [];
  });
  const snapshots = () => instance.messages.filter(message => message.kind === 'redditCookies');
  await instance.sync();
  assert.deepEqual(Array.from(snapshots().at(-1).cookies, item => [item.domain, item.name]), [
    ['.reddit.com', 'reddit_session'],
  ]);

  loggedIn = false;
  instance.events.cookieChanged({ cookie: cookie('.reddit.com', 'reddit_session') });
  await instance.sync();
  assert.equal(snapshots().at(-1).cookies.length, 0);
});

test('exports only X authentication cookies and clears them on logout', async () => {
  let loggedIn = true;
  const instance = bridge(() => loggedIn ? [
    cookie('.x.com', 'auth_token'), cookie('.x.com', 'ct0'),
    cookie('.x.com', 'tracking'), cookie('.x.com.evil.example', 'auth_token'),
    cookie('.instagram.com', 'sessionid'),
  ] : []);
  await instance.sync();
  const snapshot = instance.messages.find((message) => message.kind === 'twitterCookies');
  assert.ok(snapshot, 'X session was not sent to the native host');
  assert.deepEqual(Array.from(snapshot.cookies, item => item.name).sort(), ['auth_token', 'ct0']);
  assert.ok(snapshot.cookies.every(item => item.domain === '.x.com'));
  loggedIn = false;
  await instance.sync();
  assert.equal(instance.messages.filter(message => message.kind === 'twitterCookies').at(-1).cookies.length, 0);
});

test('manifest permits the X domains used by session synchronization', () => {
  const manifest = JSON.parse(fs.readFileSync(new URL('./manifest.json', import.meta.url), 'utf8'));
  assert.ok(manifest.host_permissions.includes('https://x.com/*'));
  assert.ok(manifest.host_permissions.includes('https://*.x.com/*'));
});

test('exports Instagram login cookies through Chrome rather than its locked database', async () => {
  const instance = bridge(() => [
    cookie('.instagram.com', 'sessionid'),
    cookie('.instagram.com', 'csrftoken'),
    cookie('.instagram.com', 'SID'),
    cookie('.instagram.com.evil.example', 'sessionid'),
    cookie('.youtube.com', 'SID'),
  ]);
  await instance.sync();
  const instagram = instance.messages.find((message) => message.kind === 'instagramCookies');
  assert.ok(instagram, 'Instagram session was not sent to the native host');
  assert.deepEqual(Array.from(instagram.cookies, (item) => item.name).sort(), ['csrftoken', 'sessionid']);
  assert.ok(instagram.cookies.every((item) => item.domain === '.instagram.com'));
  const youtube = instance.messages.find((message) => message.kind === 'youtubeCookies');
  assert.deepEqual(Array.from(youtube.cookies, (item) => item.name), ['SID']);
});

test('logout clears the saved Instagram session instead of retaining old cookies', async () => {
  const instance = bridge(() => []);
  await instance.sync();
  const instagram = instance.messages.find((message) => message.kind === 'instagramCookies');
  assert.ok(instagram);
  assert.equal(instagram.cookies.length, 0);
});

test('one site failing does not prevent the other site from synchronizing', async () => {
  const instance = bridge(() => [cookie('.instagram.com', 'sessionid'), cookie('.youtube.com', 'SID')],
    async (_host, message) => {
      if (message.kind === 'youtubeCookies') throw new Error('fixture host failure');
      return { ok: true };
    });
  await instance.sync();
  assert.ok(instance.messages.some((message) => message.kind === 'instagramCookies'));
});

test('a cookie change during synchronization queues a fresh session snapshot', async () => {
  let release;
  let first = true;
  let value = 'old-session';
  const held = new Promise((resolve) => { release = resolve; });
  const instance = bridge(() => [cookie('.instagram.com', 'sessionid', value)], async () => {
    if (first) {
      first = false;
      await held;
    }
    return { ok: true };
  });
  const pending = instance.sync();
  await new Promise((resolve) => setImmediate(resolve));
  value = 'new-session';
  instance.events.cookieChanged({ cookie: cookie('.instagram.com', 'sessionid', value) });
  release();
  await pending;
  const snapshots = instance.messages.filter((message) => message.kind === 'instagramCookies');
  assert.equal(snapshots.at(-1)?.cookies[0]?.value, 'new-session');
});

test('forwards openInSuperDownloader requests after refreshing matching site cookies', async () => {
  const messages = [];
  const events = {};
  const storageData = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });
  const chrome = {
    cookies: {
      getAll: async ({ domain }) =>
        domain === 'x.com' ? [cookie('.x.com', 'auth_token'), cookie('.x.com', 'ct0')] : [],
      onChanged: listener('cookieChanged'),
    },
    storage: {
      local: {
        get: async (key) => ({ [key]: storageData[key] }),
        set: async (obj) => { Object.assign(storageData, obj); },
      },
    },
    runtime: {
      sendNativeMessage: async (_host, message) => {
        messages.push(message);
        if (message.kind === 'openUrl') {
          return { ok: true, status: 'sent', message: '已发送到 SuperDownloader' };
        }
        if (message.kind === 'ping') {
          return { ok: true, status: 'connected', appRunning: true, version: '0.2.4' };
        }
        return { ok: true };
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
      onMessage: listener('message'),
    },
    tabs: { onActivated: listener('tabActivated') },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome, URL });
  vm.runInContext(source, context);

  const response = await new Promise((resolve) => {
    events.message(
      { type: 'openInSuperDownloader', url: 'https://x.com/alice/status/12345', source: 'twitter' },
      {},
      resolve
    );
  });

  assert.equal(response.ok, true);
  assert.equal(response.status, 'sent');
  assert.equal(messages[0].kind, 'twitterCookies');
  assert.deepEqual({ ...messages[1] }, {
    kind: 'openUrl',
    url: 'https://x.com/alice/status/12345',
    source: 'twitter',
  });

  const status = await new Promise((resolve) => {
    events.message({ type: 'getStatus' }, {}, resolve);
  });
  assert.equal(status.ok, true);
  assert.equal(status.bridge.connected, true);
  assert.equal(status.bridge.appRunning, true);
});

test('reports missing native host clearly when sending a URL fails', async () => {
  const events = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });
  const chrome = {
    cookies: { getAll: async () => [], onChanged: listener('cookieChanged') },
    runtime: {
      sendNativeMessage: async () => {
        throw new Error('Specified native messaging host not found.');
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
      onMessage: listener('message'),
    },
    tabs: { onActivated: listener('tabActivated') },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome, URL });
  vm.runInContext(source, context);

  const response = await new Promise((resolve) => {
    events.message(
      { type: 'openInSuperDownloader', url: 'https://www.bilibili.com/video/BV1xx411c7mD', source: 'bilibili' },
      {},
      resolve
    );
  });

  assert.equal(response.ok, false);
  assert.equal(response.bridgeMissing, true);
});

test('handles quickDownload silently and updates toolbar badge from getTasks', async () => {
  const messages = [];
  const badgeTexts = [];
  const events = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });
  const chrome = {
    cookies: { getAll: async () => [], onChanged: listener('cookieChanged') },
    action: {
      setBadgeText: async ({ text }) => { badgeTexts.push(text); },
      setBadgeBackgroundColor: async () => {},
    },
    runtime: {
      sendNativeMessage: async (_host, message) => {
        messages.push(message);
        if (message.kind === 'quickDownload') {
          return { ok: true, status: 'queued', taskId: 'task-1', message: '已加入后台下载队列' };
        }
        if (message.kind === 'getTasks') {
          return {
            ok: true,
            appRunning: true,
            activeCount: 2,
            tasks: [{ id: 'task-1', title: 'Demo', status: 'Downloading', progress: 45 }],
          };
        }
        return { ok: true };
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
      onMessage: listener('message'),
    },
    tabs: { onActivated: listener('tabActivated') },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome, URL });
  vm.runInContext(source, context);

  const quickRes = await new Promise((resolve) => {
    events.message(
      { type: 'quickDownload', url: 'https://www.bilibili.com/video/BV1xx411c7mD', title: 'Demo Video', source: 'bilibili' },
      {},
      resolve
    );
  });
  assert.equal(quickRes.ok, true);
  assert.equal(quickRes.status, 'queued');
  assert.equal(messages[0].kind, 'bilibiliCookies');
  assert.equal(messages[1].kind, 'quickDownload');
  assert.equal(badgeTexts.at(-1), '1');

  const tasksRes = await new Promise((resolve) => {
    events.message({ type: 'getTasks', limit: 10 }, {}, resolve);
  });
  assert.equal(tasksRes.ok, true);
  assert.equal(tasksRes.activeCount, 2);
  assert.equal(tasksRes.tasks.length, 1);
  assert.equal(badgeTexts.at(-1), '2');
});

test('forwards validated X directMedia without blocking cookie sync and records downloaded postIds', async () => {
  const messages = [];
  const storageData = {};
  const events = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });
  const chrome = {
    cookies: {
      getAll: async () => [cookie('.x.com', 'auth_token'), cookie('.x.com', 'ct0')],
      onChanged: listener('cookieChanged'),
    },
    storage: {
      local: {
        get: async (key) => ({ [key]: storageData[key] }),
        set: async (obj) => { Object.assign(storageData, obj); },
      },
    },
    runtime: {
      sendNativeMessage: async (_host, message) => {
        messages.push(message);
        if (message.kind === 'quickDownload') {
          return {
            ok: true,
            status: 'queued',
            taskId: 'direct-1',
            message: '已极速直链加入 2 个下载任务',
          };
        }
        return { ok: true };
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
      onMessage: listener('message'),
    },
    tabs: { onActivated: listener('tabActivated') },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome, URL });
  vm.runInContext(source, context);

  const quickRes = await new Promise((resolve) => {
    events.message(
      {
        type: 'quickDownload',
        url: 'https://x.com/alice/status/1890123456',
        title: 'Alice photos',
        source: 'twitter',
        directMedia: [
          {
            url: 'https://pbs.twimg.com/media/Img1?format=jpg&name=orig',
            filename: 'alice-1890123456-img1.jpg',
            mediaType: 'image',
          },
          {
            url: 'https://video.twimg.com/tweet_video/Gif2.mp4',
            filename: 'alice-1890123456-gif2.mp4',
            mediaType: 'gif',
          },
          {
            url: 'https://evil.example/payload.exe',
            filename: 'bad.exe',
            mediaType: 'image',
          },
        ],
      },
      {},
      resolve
    );
  });

  assert.equal(quickRes.ok, true);
  assert.equal(quickRes.direct, true);
  assert.equal(quickRes.count, 2);
  // Direct media skips synchronous cookie sync round-trip.
  assert.equal(messages.length, 1);
  assert.equal(messages[0].kind, 'quickDownload');
  assert.equal(messages[0].directMedia.length, 2);
  assert.deepEqual(
    Array.from(messages[0].directMedia, (item) => item.url),
    [
      'https://pbs.twimg.com/media/Img1?format=jpg&name=orig',
      'https://video.twimg.com/tweet_video/Gif2.mp4',
    ]
  );

  const downloaded = await new Promise((resolve) => {
    events.message({ type: 'getTwitterDownloadedPosts' }, {}, resolve);
  });
  assert.equal(downloaded.ok, true);
  assert.deepEqual(Array.from(downloaded.postIds), ['1890123456']);
});

test('syncs Bilibili, Douyin, and Xiaohongshu session cookies with strict allowlists', async () => {
  const manifest = JSON.parse(fs.readFileSync(new URL('./manifest.json', import.meta.url), 'utf8'));
  assert.ok(manifest.host_permissions.includes('https://*.bilibili.com/*'));
  assert.ok(manifest.host_permissions.includes('https://*.douyin.com/*'));
  assert.ok(manifest.host_permissions.includes('https://*.xiaohongshu.com/*'));

  const instance = bridge((domain) => {
    if (domain === 'bilibili.com') {
      return [
        cookie('.bilibili.com', 'SESSDATA'),
        cookie('.bilibili.com', 'buvid3'),
        cookie('.bilibili.com', 'ignored_tracker'),
        cookie('.bilibili.com.evil.example', 'SESSDATA'),
      ];
    }
    if (domain === 'douyin.com') {
      return [
        cookie('.douyin.com', 'sessionid'),
        cookie('.douyin.com', 'ttwid'),
        cookie('.douyin.com', 'noise_cookie'),
      ];
    }
    if (domain === 'xiaohongshu.com') {
      return [
        cookie('.xiaohongshu.com', 'web_session'),
        cookie('.xiaohongshu.com', 'a1'),
        cookie('.xiaohongshu.com', 'unrelated'),
      ];
    }
    return [];
  });

  await instance.sync();
  const bili = instance.messages.find((m) => m.kind === 'bilibiliCookies');
  const douyin = instance.messages.find((m) => m.kind === 'douyinCookies');
  const xhs = instance.messages.find((m) => m.kind === 'xiaohongshuCookies');
  assert.deepEqual(Array.from(bili.cookies, (c) => c.name).sort(), ['SESSDATA', 'buvid3']);
  assert.deepEqual(Array.from(douyin.cookies, (c) => c.name).sort(), ['sessionid', 'ttwid']);
  assert.deepEqual(Array.from(xhs.cookies, (c) => c.name).sort(), ['a1', 'web_session']);
});

test('syncs Threads, Weibo, TikTok, Kuaishou, and Pinterest session cookies with strict allowlists', async () => {
  const manifest = JSON.parse(fs.readFileSync(new URL('./manifest.json', import.meta.url), 'utf8'));
  for (const perm of [
    'https://*.threads.net/*',
    'https://*.threads.com/*',
    'https://*.weibo.com/*',
    'https://*.weibo.cn/*',
    'https://*.tiktok.com/*',
    'https://*.kuaishou.com/*',
    'https://*.pinterest.com/*',
  ]) {
    assert.ok(manifest.host_permissions.includes(perm), `missing host permission ${perm}`);
  }

  const instance = bridge((domain) => {
    if (domain === 'threads.net') {
      return [
        cookie('.threads.net', 'sessionid'),
        cookie('.threads.net', 'csrftoken'),
        cookie('.threads.net', 'noise'),
        cookie('.threads.net.evil.example', 'sessionid'),
      ];
    }
    if (domain === 'weibo.com') {
      return [
        cookie('.weibo.com', 'SUB'),
        cookie('.weibo.com', 'SUBP'),
        cookie('.weibo.com', 'tracker'),
      ];
    }
    if (domain === 'tiktok.com') {
      return [
        cookie('.tiktok.com', 'sessionid'),
        cookie('.tiktok.com', 'ttwid'),
        cookie('.tiktok.com', 'irrelevant'),
      ];
    }
    if (domain === 'kuaishou.com') {
      return [
        cookie('.kuaishou.com', 'kuaishou.server.web_st'),
        cookie('.kuaishou.com', 'did'),
        cookie('.kuaishou.com', 'ignored'),
      ];
    }
    if (domain === 'pinterest.com') {
      return [
        cookie('.pinterest.com', '_auth', '1'),
        cookie('.pinterest.com', '_pinterest_sess'),
        cookie('.pinterest.com', 'noise'),
      ];
    }
    return [];
  });

  await instance.sync();
  const threads = instance.messages.find((m) => m.kind === 'threadsCookies');
  const weibo = instance.messages.find((m) => m.kind === 'weiboCookies');
  const tiktok = instance.messages.find((m) => m.kind === 'tiktokCookies');
  const kuaishou = instance.messages.find((m) => m.kind === 'kuaishouCookies');
  const pinterest = instance.messages.find((m) => m.kind === 'pinterestCookies');

  assert.deepEqual(Array.from(threads.cookies, (c) => c.name).sort(), ['csrftoken', 'sessionid']);
  assert.deepEqual(Array.from(weibo.cookies, (c) => c.name).sort(), ['SUB', 'SUBP']);
  assert.deepEqual(Array.from(tiktok.cookies, (c) => c.name).sort(), ['sessionid', 'ttwid']);
  assert.deepEqual(Array.from(kuaishou.cookies, (c) => c.name).sort(), ['did', 'kuaishou.server.web_st']);
  assert.deepEqual(Array.from(pinterest.cookies, (c) => c.name).sort(), ['_auth', '_pinterest_sess']);
});

test('takes over large browser downloads only when threshold met and desktop app accepts', async () => {
  const messages = [];
  const cancelledIds = [];
  const erasedIds = [];
  const events = {};
  const storageData = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });
  let desktopRunning = true;

  const chrome = {
    cookies: { getAll: async () => [], onChanged: listener('cookieChanged') },
    storage: {
      local: {
        get: async (key) => ({ [key]: storageData[key] }),
        set: async (obj) => { Object.assign(storageData, obj); },
      },
    },
    downloads: {
      onCreated: listener('downloadCreated'),
      cancel: async (id) => { cancelledIds.push(id); },
      erase: async ({ id }) => { erasedIds.push(id); },
    },
    runtime: {
      sendNativeMessage: async (_host, message) => {
        messages.push(message);
        if (message.kind === 'downloadFile') {
          return desktopRunning
            ? { ok: true, status: 'queued', taskId: 'file-100' }
            : { ok: false, status: 'offline', appRunning: false };
        }
        return { ok: true };
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
      onMessage: listener('message'),
    },
    tabs: { onActivated: listener('tabActivated') },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome, URL });
  vm.runInContext(source, context);

  // Small file (< 50 MB default) is ignored
  const smallResult = await vm.runInContext(
    `handleDownloadCreated({ id: 1, url: 'https://cdn.example.com/small.zip', fileSize: 5 * 1024 * 1024 })`,
    context
  );
  assert.equal(smallResult.takenOver, false);
  assert.equal(messages.length, 0);

  // Large file (>= 50 MB) is handed off and cancelled in Chrome
  const largeResult = await vm.runInContext(
    `handleDownloadCreated({ id: 2, finalUrl: 'https://cdn.example.com/ubuntu.iso', filename: '/tmp/ubuntu.iso', fileSize: 120 * 1024 * 1024 })`,
    context
  );
  assert.equal(largeResult.takenOver, true);
  assert.equal(largeResult.taskId, 'file-100');
  assert.equal(messages.at(-1).kind, 'downloadFile');
  assert.equal(messages.at(-1).filename, 'ubuntu.iso');
  assert.deepEqual(cancelledIds, [2]);
  assert.deepEqual(erasedIds, [2]);

  // When desktop app is offline, browser download is left intact
  desktopRunning = false;
  const offlineResult = await vm.runInContext(
    `handleDownloadCreated({ id: 3, url: 'https://cdn.example.com/archive.tar.gz', fileSize: 80 * 1024 * 1024 })`,
    context
  );
  assert.equal(offlineResult.takenOver, false);
  assert.deepEqual(cancelledIds, [2]);
});

test('resolves redirected GitHub release filenames via onDeterminingFilename and query/url fallbacks', async () => {
  const messages = [];
  const cancelledIds = [];
  const erasedIds = [];
  const events = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });

  const chrome = {
    cookies: { getAll: async () => [], onChanged: listener('cookieChanged') },
    downloads: {
      onCreated: listener('downloadCreated'),
      onDeterminingFilename: listener('determiningFilename'),
      cancel: async (id) => { cancelledIds.push(id); },
      erase: async ({ id }) => { erasedIds.push(id); },
    },
    runtime: {
      sendNativeMessage: async (_host, message) => {
        messages.push(message);
        return { ok: true, status: 'queued', taskId: `file-${messages.length}` };
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
      onMessage: listener('message'),
    },
    tabs: { onActivated: listener('tabActivated') },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome, URL });
  vm.runInContext(source, context);

  // When onDeterminingFilename is available, it takes precedence over onCreated
  assert.equal(typeof events.determiningFilename, 'function');
  assert.equal(events.downloadCreated, undefined);

  // 1. onDeterminingFilename provides Chrome-resolved filename and calls suggest()
  let suggestCalled = 0;
  const isAsync = events.determiningFilename(
    {
      id: 10,
      url: 'https://github.com/Niko1221/Strata/releases/download/v0.2.32/Strata-0.2.32-windows-x64-setup.exe',
      finalUrl: 'https://release-assets.githubusercontent.com/github-production-release-asset/1385946301/918bd0d3-5b7d-4ada-be50-36a02bba1023?sp=r',
      filename: 'Strata-0.2.32-windows-x64-setup.exe',
      fileSize: 104628401,
    },
    () => { suggestCalled += 1; }
  );
  assert.equal(isAsync, true);
  await new Promise((resolve) => setImmediate(resolve));
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(suggestCalled, 1);
  assert.equal(messages.at(-1).kind, 'downloadFile');
  assert.equal(messages.at(-1).filename, 'Strata-0.2.32-windows-x64-setup.exe');
  assert.deepEqual(cancelledIds, [10]);
  assert.deepEqual(erasedIds, [10]);

  // 2. Empty item.filename extracts filename from response-content-disposition / rscd query param
  const queryRes = await vm.runInContext(
    `handleDownloadCreated({
      id: 11,
      url: 'https://github.com/Niko1221/Strata/releases/download/v0.2.32/Strata-0.2.32-windows-x64-setup.exe',
      finalUrl: 'https://release-assets.githubusercontent.com/github-production-release-asset/1385946301/918bd0d3-5b7d-4ada-be50-36a02bba1023?rscd=attachment%3B+filename%3DStrata-0.2.32-windows-x64-setup.exe',
      filename: '',
      fileSize: 104628401,
    })`,
    context
  );
  assert.equal(queryRes.takenOver, true);
  assert.equal(messages.at(-1).filename, 'Strata-0.2.32-windows-x64-setup.exe');

  // 3. Empty item.filename with UUID finalUrl without query params falls back to original item.url basename
  const fallbackRes = await vm.runInContext(
    `handleDownloadCreated({
      id: 12,
      url: 'https://github.com/Niko1221/Strata/releases/download/v0.2.32/Strata-0.2.32-windows-x64-setup.exe',
      finalUrl: 'https://release-assets.githubusercontent.com/github-production-release-asset/1385946301/918bd0d3-5b7d-4ada-be50-36a02bba1023',
      filename: '',
      fileSize: 104628401,
    })`,
    context
  );
  assert.equal(fallbackRes.takenOver, true);
  assert.equal(messages.at(-1).filename, 'Strata-0.2.32-windows-x64-setup.exe');

  // 4. Non-taken-over download in onDeterminingFilename still invokes suggest()
  let smallSuggestCalled = 0;
  events.determiningFilename(
    {
      id: 13,
      url: 'https://example.com/tiny.zip',
      filename: 'tiny.zip',
      fileSize: 1024,
    },
    () => { smallSuggestCalled += 1; }
  );
  await new Promise((resolve) => setImmediate(resolve));
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(smallSuggestCalled, 1);
  assert.ok(!cancelledIds.includes(13));
});

test('sniffs HLS/MP4 media streams per tab, filters segments, and forwards Referer', async () => {
  const messages = [];
  const events = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });
  const chrome = {
    cookies: { getAll: async () => [], onChanged: listener('cookieChanged') },
    webRequest: {
      onBeforeSendHeaders: listener('beforeSendHeaders'),
      onHeadersReceived: listener('headersReceived'),
    },
    tabs: {
      onActivated: listener('tabActivated'),
      onRemoved: listener('tabRemoved'),
      onUpdated: listener('tabUpdated'),
    },
    runtime: {
      sendNativeMessage: async (_host, message) => {
        messages.push(message);
        return { ok: true, status: 'queued', taskId: 'stream-1' };
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
      onMessage: listener('message'),
    },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome, URL });
  vm.runInContext(source, context);

  // Sniff an m3u8 manifest with Referer
  events.beforeSendHeaders({
    tabId: 42,
    requestId: 'req-1',
    url: 'https://video.example.com/live/master.m3u8?token=abc',
    requestHeaders: [{ name: 'Referer', value: 'https://site.example.com/watch/1' }],
  });
  // Segment (.ts) and YouTube internal videoplayback must be ignored
  events.beforeSendHeaders({
    tabId: 42,
    requestId: 'req-2',
    url: 'https://video.example.com/live/seg-001.ts',
    requestHeaders: [],
  });
  events.beforeSendHeaders({
    tabId: 42,
    requestId: 'req-3',
    url: 'https://rr1---sn.googlevideo.com/videoplayback?id=123',
    requestHeaders: [],
  });
  // Small MP4 preview (< 512 KB) via headers must be ignored, large MP4 accepted
  events.headersReceived({
    tabId: 42,
    requestId: 'req-4',
    url: 'https://cdn.example.com/thumb.mp4',
    responseHeaders: [
      { name: 'Content-Type', value: 'video/mp4' },
      { name: 'Content-Length', value: '102400' },
    ],
  });
  events.headersReceived({
    tabId: 42,
    requestId: 'req-5',
    url: 'https://cdn.example.com/full-movie.mp4',
    initiator: 'https://site.example.com',
    responseHeaders: [
      { name: 'Content-Type', value: 'video/mp4' },
      { name: 'Content-Length', value: String(15 * 1024 * 1024) },
    ],
  });

  const sniffed = await new Promise((resolve) => {
    events.message({ type: 'getSniffedStreams', tabId: 42 }, {}, resolve);
  });
  assert.equal(sniffed.ok, true);
  assert.equal(sniffed.streams.length, 2);
  const hls = sniffed.streams.find((s) => s.streamType === 'HLS');
  assert.equal(hls.name, 'master.m3u8');
  assert.equal(hls.referer, 'https://site.example.com/watch/1');

  // Downloading the sniffed stream forwards referer to native host
  const dlRes = await new Promise((resolve) => {
    events.message(
      {
        type: 'quickDownload',
        url: hls.url,
        title: 'Lesson 1',
        source: 'stream-sniffer',
        referer: hls.referer,
      },
      {},
      resolve
    );
  });
  assert.equal(dlRes.ok, true);
  assert.equal(messages.at(-1).kind, 'quickDownload');
  assert.equal(messages.at(-1).referer, 'https://site.example.com/watch/1');

  // Closing the tab cleans up sniffed streams
  events.tabRemoved(42);
  const afterClose = await new Promise((resolve) => {
    events.message({ type: 'getSniffedStreams', tabId: 42 }, {}, resolve);
  });
  assert.equal(afterClose.streams.length, 0);
});

test('records downloaded media keys across platforms and seeds history from desktop tasks', async () => {
  const storage = {};
  const events = {};
  const listener = (name) => ({ addListener(fn) { events[name] = fn; } });
  const chrome = {
    cookies: {
      getAll: async () => [],
      onChanged: listener('cookieChanged'),
    },
    storage: {
      local: {
        get: async (key) => ({ [key]: storage[key] }),
        set: async (patch) => { Object.assign(storage, patch); },
      },
    },
    runtime: {
      sendNativeMessage: async (_host, message) => {
        if (message.kind === 'quickDownload') {
          return { ok: true, status: 'queued', taskId: 'task-yt-1' };
        }
        if (message.kind === 'getTasks') {
          return {
            ok: true,
            appRunning: true,
            activeCount: 1,
            tasks: [
              { id: 't1', url: 'https://www.youtube.com/watch?v=OldVid12345&t=12', status: 'Completed' },
              { id: 't2', url: 'https://www.bilibili.com/video/BV1xx411c7mD/?p=2&spm_id_from=333', status: 'Downloading' },
              { id: 't3', url: 'https://www.youtube.com/watch?v=FailedVid99', status: 'Failed' },
            ],
          };
        }
        return { ok: true };
      },
      onInstalled: listener('installed'),
      onStartup: listener('startup'),
      onMessage: listener('message'),
    },
    tabs: { onActivated: listener('tabActivated') },
    alarms: { create() {}, onAlarm: listener('alarm') },
  };
  const context = vm.createContext({ chrome, URL });
  vm.runInContext(source, context);

  const dlRes = await new Promise((resolve) => {
    events.message(
      {
        type: 'quickDownload',
        url: 'https://www.youtube.com/watch?v=HA1YJSt3fFs&list=PL123',
        title: 'Demo Video',
        source: 'youtube',
      },
      {},
      resolve
    );
  });
  assert.equal(dlRes.ok, true);
  assert.deepEqual(Array.from(storage.sd_downloaded_media_keys || []), ['youtube:HA1YJSt3fFs']);

  // getTasks seeds Completed and Downloading items into persistent downloaded history, skipping Failed
  const tasksRes = await new Promise((resolve) => {
    events.message({ type: 'getTasks', limit: 12 }, {}, resolve);
  });
  assert.equal(tasksRes.ok, true);

  const keysRes = await new Promise((resolve) => {
    events.message({ type: 'getDownloadedMediaKeys' }, {}, resolve);
  });
  assert.equal(keysRes.ok, true);
  assert.ok(keysRes.keys.includes('youtube:HA1YJSt3fFs'));
  assert.ok(keysRes.keys.includes('youtube:OldVid12345'));
  assert.ok(keysRes.keys.includes('bilibili:BV1xx411c7mD:p2'));
  assert.equal(keysRes.keys.includes('youtube:FailedVid99'), false);
});
