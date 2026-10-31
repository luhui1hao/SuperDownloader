# X Session Bridge Implementation Plan

**Goal:** Download X posts visible in signed-in Chrome when guest requests return a bare TweetTombstone and direct cookie database access fails.

**Architecture:** Extend the existing Chrome Native Messaging bridge with an isolated X cookie snapshot. Read only `auth_token` and `ct0` from x.com; recognize both x.com and twitter.com request URLs. Require current nonempty values for both cookies before using the snapshot. Preserve other browsers and manual cookie import.

**Tech Stack:** Chrome MV3, Rust/Tauri, TypeScript, yt-dlp extractor plugins.

The existing bridge avoids direct access to Chrome's locked/encrypted database. Manual cookies.txt import remains available; closing Chrome does not reliably address encryption. A bare anonymous tombstone offers authentication; authenticated tombstones and explicit deletion responses retain unavailable errors.

1. Add regression tests for X extension export/domain filtering/logout, backend cookie selection/expiry, and frontend bridge recovery. Run them before implementation.
2. Extend `browser-extension/background.js` and `manifest.json`, `src-tauri/src/browser_cookies.rs`, and `src/lib/platform.ts`. Keep X cookies isolated from YouTube/Instagram.
3. Update bridge descriptions and usage docs. Run frontend tests/build, Rust tests, and Python extractor regressions.
4. Build and stage the updated application/native host locally with backups. The user reloads the Chrome extension to grant the added X host permissions. Verify real parsing/download after synchronization; do not claim end-to-end success before this step.

Validation: frontend, extension, Rust, and extractor regression tests passed;
the production application was built and installed locally. The user confirmed
that downloading works after the update. Agent-driven live verification was
limited by the browser control tool's URL detection check.
