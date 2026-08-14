# Task Center Enhancement Design

## Purpose

SuperDownloader already supports video, direct-file, and BitTorrent downloads, but completed work becomes difficult to navigate as the persisted task list grows. The next increment turns the existing History tab into a compact task center without changing the downloader architecture or adding another download protocol.

## User experience

The History tab keeps the current task cards and adds a dense toolbar above them. A search field matches task title, source URL, and final file path. Two segmented filter groups narrow results by task type (all, video, file, or BT) and terminal status (all, completed, failed, or cancelled). The heading reports both the visible result count and the total history count, so an empty filtered result is distinguishable from an empty history.

The destructive action is labelled “清空历史” and explains that downloaded files are not deleted. It requires explicit confirmation, disables itself while running, and reports a recoverable inline error if persistence fails. Clearing history removes every terminal task, regardless of the active filters; pending, downloading, and paused tasks are preserved.

The visual direction remains a compact, utilitarian desktop tool: restrained borders, small segmented controls, clear status color, and no new decorative system. This keeps the feature coherent with the current application rather than introducing a second visual language.

## Architecture and data flow

Filtering is a pure frontend operation over the Zustand task snapshot. Shared helpers define terminal-task detection, text normalization, filtering, and type/status counts; this makes the behavior testable without a browser DOM.

Bulk deletion crosses the Tauri boundary once through a new `clear_history` command. `DownloadManager` removes terminal tasks while holding the task mutex, persists the remaining map atomically through the existing task store, and restores the removed entries if persistence fails. The command returns the number removed. After success, Zustand immediately removes terminal tasks from its local state; later progress events continue to update active tasks normally.

No downloaded file or partial file is deleted. No schema migration is needed because the persisted task format is unchanged.

## Error handling and verification

- Search is case-insensitive and trims surrounding whitespace.
- A failed clear operation leaves both backend and frontend task state unchanged.
- Active and paused tasks cannot be removed by bulk cleanup.
- Filter helpers receive unit coverage for text, type, status, and combined filters.
- Rust tests cover mixed task states and persisted results.
- Store tests cover the command name, immediate local update, return count, and failure preservation.
- Final verification runs frontend tests/build, Rust formatting, Rust tests, and strict Clippy.
