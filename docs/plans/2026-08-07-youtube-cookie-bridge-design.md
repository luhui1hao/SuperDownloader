# YouTube Cookie Bridge Design

## Goal

Make YouTube parsing automatic after a one-time Chrome extension setup, without reading or decrypting Chrome's cookie database and without closing Chrome.

## Flow

1. The MV3 extension reads only cookies covered by its YouTube/Google host permissions.
2. It sends a filtered cookie payload through Chrome Native Messaging.
3. The Rust native host validates the caller origin, filters the payload again, and atomically writes a Netscape cookie file under the app config directory.
4. The downloader automatically discovers that fixed cookie file and passes it to yt-dlp.

## Security boundaries

- The extension has no permission to read arbitrary sites.
- The native host accepts one fixed extension origin and writes only one fixed file path.
- Cookie values are never logged or returned to the UI.
- The app does not open, copy, or unlock the Chrome cookie database.

## Setup

The installer registers the native host in the current user's Chrome registry hive and opens `chrome://extensions`. The user loads the checked-in `browser-extension` directory once. After that, the extension refreshes the cookie file on startup, tab activation, cookie changes, and a five-minute alarm.
