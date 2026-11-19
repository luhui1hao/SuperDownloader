# Clear Invalid Records Implementation Plan

**Goal:** Clear failed/cancelled records and completed records whose local files no longer exist with one click. Preserve completed records with existing files, pending/downloading/paused tasks, and all files. The user explicitly confirmed this cleanup scope.

**Architecture:** Reuse the backend's atomic bulk history cleanup with an explicit scope. Enrich task-list responses with a computed `file_missing` flag, keeping availability out of persisted history. Refresh availability when the application regains focus. Recheck paths at cleanup time, preserve recoverable video filenames and inaccessible storage, and return removed IDs so the frontend removes exactly that snapshot. Invalidate older refreshes to prevent removed records from reappearing. Reuse one compact button across downloads, files and history.

**Tech Stack:** Rust/Tauri, React, TypeScript, Zustand, Vitest.

1. Add backend regression coverage for cleanup scope, persisted state, file preservation and rollback on write failure. Add store tests for command failure and concurrent task updates.
2. Implement `clear_invalid_records` and register the command. Keep the existing full-history cleanup API unchanged.
3. Add a shared button showing the eligible count, disabled/loading states, and inline success/error feedback. Match the existing small, outlined toolbar controls. One click clears records without another confirmation dialog.
4. Run Rust tests/formatting/Clippy, frontend tests and production build. Verify the toolbar visually with fixture records; leave real user history intact during UI verification.
5. Build and update the installed application when no downloads are running. Preserve the prior executable as a backup.
