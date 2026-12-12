# AGENTS.md

Concise engineering & product rules for AI agents working on **DesktopCalendar（桌面日历）**.

## 1. Architecture & Invariants
- **Stack**: Tauri v2 + Rust (`rusqlite` bundled, `axum`, `reqwest` with `gzip`) + Vue 3 (`<script setup>` TS) + Tailwind CSS v4.
- **Single Entity**: Only `Todo` (`task` | `meeting`). Meetings require `timed` schedule with `end_at`, auto-complete once after `end_at` (`auto_completed_at` prevents re-checking after manual uncheck).
- **Unidirectional Sync**: External sources (`ics`, `http_pull`, `local_push`, local `.ics`/`.json` import) only update title, schedule, kind, and link — **never** overwrite local `important`, `urgent`, `notes`, `remind_before_minutes`, or `completed_at`.
- **Per-Source Config**: `source.config_json.show_in_todos` controls whether a source appears in Quadrants/List (Calendar always shows all); `ics` defaults to `false`. `source.enabled` controls background auto-sync polling; `local_import: true` sources have no auto-sync.
- **Local Server**: Optional `127.0.0.1:<port>` Axum server (default off, Bearer auth) exposes `/mcp` (Streamable HTTP `2025-03-26`, 8 tools + 3 resources) and `/api/v1` push API. Any mutation emits `todos:changed`.
- **Portable Mode**: If `portable.flag` exists next to the binary, SQLite DB is stored at `<exe_dir>/data/data.db` instead of OS app data dir.
- **Update Check**: `check_for_updates` queries GitHub Releases API (`SukiEva/DesktopCalendar`) and falls back to `/releases/latest` HTTP redirect on 403/429 rate limits.

## 2. UI & Design System (`docs/design-system.md`)
- **Theme Tokens Only**: Always use CSS variables from `src/themes/presets.ts` (except `#C5503B` for danger/error). Never hardcode light/dark surface or text colors.
- **Glass Transparency**: Opacity scales `--bg-alpha` + `color-mix()` on backgrounds/surfaces only; muted inks auto-boost contrast and add `--glass-text-shadow` below `0.72`. Modals live outside the translucent shell and stay 100% solid.
- **Switches**: ALL boolean on/off controls MUST use `src/components/ToggleSwitch.vue` (`sm` / `md`). Never use `<input type="checkbox">` or text badges as toggles.
- **Modals & Tooltips**:
  - Settings modal (`SourcesModal.vue`) MUST stay fixed `680×500px` across all tabs (`General`, `Appearance`, `Reminders`, `Calendars`, `AI & API`, `About`).
  - Todo creation always uses `TodoEditorModal.vue` (no inline creation).
  - Use `InfoTooltip.vue` (`<Teleport to="body">` + `position: fixed`) for contextual hints; avoid parenthetical hint clutter.
- **WebView Drag & Drop**:
  - Keep `"dragDropEnabled": false` in `src-tauri/tauri.conf.json` so Tauri v2 does not swallow macOS WKWebView HTML5 drag-and-drop.
  - Always use `src/utils/dragState.ts` (`beginTodoDrag`, `readDraggedTodoId`, `isLeavingContainer`) + `dropEffect = 'move'`.
  - Cards are dragged directly (no grip handle icon). Quadrants and List auto-sort by time (no manual vertical reordering); support cross-quadrant drag and drag-to-calendar.

## 3. Copy & i18n
- Maintain 100% `zh-CN` (`桌面日历`) and `en-US` (`DesktopCalendar`) parity across `src/i18n/index.ts`, `src/themes/presets.ts` (`nameEn`), and `src/data/icsPresets.ts` (`nameEn`, `descriptionEn`).
- Keep all user-facing labels and `?` tooltips plain and jargon-free (no `Streamable HTTP`, `Bearer Token`, `单向流入`, or `GitHub` in general UI; technical details belong only in `AI & API` code snippets).

## 4. Verification & Git Workflow
- **Checks**: Run `pnpm build` (`vue-tsc --noEmit && vite build`) and `cd src-tauri && cargo test` before committing.
- **Preview**: `pnpm dev` runs browser preview (`http://localhost:1420`) with in-memory fallback in `src/api/tauri.ts`; `pnpm tauri dev` runs the native desktop app.
- **Commits**: Split changes into feature-grouped Conventional Commits (`feat(...)`, `fix(...)`, `docs(...)`, `ci(...)`).
- **CI**: `.github/workflows/ci-release.yml` tests & builds macOS (`arm64` + `x64`), Windows (NSIS/MSI + `portable.zip`), and Linux (`.deb`/`.rpm`/`.AppImage`).
