import test from "node:test";
import assert from "node:assert/strict";
import "./batch-collector.js";

const {
  collectPageMediaItems,
  upgradeImageUrl,
  classifyPostLink,
} = globalThis.SdBatchCollector;

test("upgrades Twitter and Pinterest image URLs to original quality", () => {
  assert.equal(
    upgradeImageUrl("https://pbs.twimg.com/media/AbCdEf.jpg?format=jpg&name=small"),
    "https://pbs.twimg.com/media/AbCdEf.jpg?format=jpg&name=orig"
  );
  assert.equal(
    upgradeImageUrl("https://i.pinimg.com/736x/aa/bb/cc.jpg"),
    "https://i.pinimg.com/originals/aa/bb/cc.jpg"
  );
});

test("collects videos, large images, and platform post links while filtering tiny icons", () => {
  const fakeDoc = {
    querySelectorAll(selector) {
      if (selector === "video") {
        return [
          {
            currentSrc: "https://cdn.example.com/clip.mp4",
            poster: "https://cdn.example.com/poster.jpg",
            title: "Demo Clip",
          },
          { currentSrc: "blob:https://example.com/ignored" },
        ];
      }
      if (selector === "img") {
        return [
          {
            src: "https://pbs.twimg.com/media/Photo1.jpg?name=medium",
            naturalWidth: 1200,
            naturalHeight: 900,
            alt: "Sunset",
          },
          {
            src: "https://cdn.example.com/avatar.png",
            naturalWidth: 48,
            naturalHeight: 48,
            alt: "Tiny Avatar",
          },
        ];
      }
      if (selector === "a[href]") {
        return [
          { href: "https://www.bilibili.com/video/BV1xx411c7mD", textContent: "B站测试视频" },
          { href: "https://www.threads.net/@user/post/C9AbCd", textContent: "Threads 帖子" },
          { href: "https://example.com/about", textContent: "About" },
        ];
      }
      return [];
    },
  };

  const items = collectPageMediaItems(fakeDoc, "https://example.com/feed");
  assert.equal(items.length, 4);
  assert.equal(items[0].kind, "video");
  assert.equal(items[1].kind, "image");
  assert.equal(items[1].url, "https://pbs.twimg.com/media/Photo1.jpg?name=orig");
  assert.equal(items[2].kind, "post");
  assert.equal(items[2].platform, "bilibili");
  assert.equal(items[3].kind, "post");
  assert.equal(items[3].platform, "threads");
  assert.equal(classifyPostLink("https://www.youtube.com/shorts/dQw4w9WgXcQ"), "youtube");
});
