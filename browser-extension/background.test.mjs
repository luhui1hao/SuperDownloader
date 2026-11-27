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
