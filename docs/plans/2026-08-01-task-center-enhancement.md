# Task Center Enhancement Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add searchable, filterable download history with accurate counts and safe one-click cleanup of terminal tasks.

**Architecture:** Keep task data in the existing Zustand store and `DownloadManager`. Implement filtering as pure TypeScript helpers, and implement bulk cleanup as one transactional Tauri command that reuses atomic task persistence and rolls memory state back on failure.

**Tech Stack:** React 19, TypeScript, Zustand, Vitest, Rust 2021, Tokio, Tauri 2.

---

### Task 1: Pure history filtering

**Files:**
- Create: `src/lib/taskFilters.ts`
- Create: `src/lib/taskFilters.test.ts`

**Steps:**
1. Write failing tests for case-insensitive title/URL/path search, task-type filtering, status filtering, combined filters, and terminal-task recognition.
2. Run `npm test -- src/lib/taskFilters.test.ts` and confirm the missing module failure.
3. Add typed filter options and pure `filterHistoryTasks` / `isTerminalTask` helpers.
4. Run the focused test and confirm it passes.

### Task 2: Transactional backend cleanup

**Files:**
- Modify: `src-tauri/src/downloader.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

**Steps:**
1. Add a Rust test with completed, failed, cancelled, downloading, and paused tasks.
2. Run the focused Rust test and confirm `clear_history` is missing.
3. Implement `DownloadManager::clear_history`, collecting removed terminal entries, atomically persisting the survivors, and restoring entries on persistence failure.
4. Expose `commands::clear_history` and register it in the Tauri invoke handler.
5. Run the focused Rust test and confirm only terminal tasks are removed and the persisted file contains active tasks.

### Task 3: Frontend store action

**Files:**
- Modify: `src/stores/downloadStore.ts`
- Modify: `src/stores/downloadStore.test.ts`

**Steps:**
1. Add a failing store test asserting `clear_history` is invoked once, the returned count is exposed, and terminal local tasks are removed.
2. Add a failure test asserting local tasks remain unchanged when the invoke rejects.
3. Add `clearHistory(): Promise<number>` to the store and implement the immediate post-success state update using `isTerminalTask`.
4. Run `npm test -- src/stores/downloadStore.test.ts` and confirm both paths pass.

### Task 4: History task-center UI

**Files:**
- Modify: `src/components/History.tsx`
- Modify: `src/components/TaskList.tsx`

**Steps:**
1. Add controlled search, type, and status filter state to History.
2. Render a compact toolbar with accessible labels, result count, and clear-history button.
3. Require confirmation before cleanup, disable the button while pending, and render an inline failure message.
4. Add a filtered-empty state that preserves the controls and offers a reset action.
5. Correct the video-task heading to use the video task count instead of the global task count.
6. Run TypeScript and production build verification.

### Task 5: Full verification

**Files:**
- Modify only files required by verification failures.

**Steps:**
1. Run `npm test` and expect all frontend tests to pass.
2. Run `npm run build` and expect TypeScript and Vite production build to succeed.
3. Run `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`.
4. Run `cargo test --manifest-path src-tauri/Cargo.toml`.
5. Run `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings`.
6. Run `git status --short` and confirm only intentional source, test, and plan files changed.
