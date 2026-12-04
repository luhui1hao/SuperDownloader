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
