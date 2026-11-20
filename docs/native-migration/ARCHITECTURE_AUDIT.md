# Office Break — Architecture & Compatibility Audit (`ZEN-AUDIT-001`)

**Authoritative Baseline:** Office Break `v2.6.6` (`versionCode 266`, side-by-side package `com.storytold.officebreak.molten`; production target `com.storytold.officebreak`)  
**Audit Scope:** Phase 0 (`ZEN-AUDIT-001`) — read-only architectural audit prior to Phase 1 native Kotlin/Compose migration. No application code modified.

---

## 1. Current Architecture Overview

Office Break is an **offline-first** Android office suite (`minSdk 29`, `targetSdk 36`, `compileSdk 36`, zero `INTERNET` permission) combining a **Java Android shell** with a **WebView-hosted HTML/CSS/JS Hub** (`index.html`) and **three Rust/WebAssembly editing engines** hosted inside isolated `<iframe>` sessions.

### Entry Points & Web Layer (`assets/public/`)
| File | Role |
| :--- | :--- |
| `index.html` | Top-level Hub (sidebar, template gallery, document feed, search/sort/tags, favorites, multi-tab `#ob-suite-bar`, Settings modal, Create/Share/Rename/Delete modals, Print view). |
| `android-bridge.js` | Exposes `window.OfficeBreakAndroid` wrapping `window.ObNative` (with `window.parent.ObNative` fallback for iframes). Loaded by `index.html` and all 3 engine wrappers. |
| `office-break-shared.js` | IndexedDB persistence (`ob_projects`, `ob_autosave`), project metadata, atomic delete, shared suite clipboard, byte formatting. |
| `molten-motion.js` | `MS-MOTION-001` demand-driven spring-damper animation engine (`M1`–`M9`), FLIP selection morphing, trigger-origin modal expansion, adaptive quality, `visibilitychange` lifecycle. |
| `migrate.html` | One-time `file://` → `https://appassets.androidplatform.net/` IndexedDB/localStorage migration bridge. |
| `docbreak-engine.html` | Doc Break wrapper for `wordcraft-web-bc9cdbc0b42827ee_bg.wasm` (60.99 MB, WordCraft 0.18.1). |
| `gridcraft-engine.html` | Eclipse Break wrapper for `gridcraft-web-fdc723373f2aa0d8_bg.wasm` (26.30 MB, GridCraft 0.19.1). |
| `deckcraft-engine.html` | Slide Break wrapper for `deckcraft-web-f863e8c546b80fd1_bg.wasm` (33.16 MB, DeckCraft 0.18.1). |

---

## 2. Native Android Java Components (`android/app/src/main/java/com/storytold/officebreak/`)

| Class | Responsibility |
| :--- | :--- |
| `MainActivity.java` | Single-task host `Activity` (`hardwareAccelerated="true"`, `windowSoftInputMode="adjustPan"`), `WindowInsetsCompat` padding, `OnBackPressedCallback`, SAF `ACTION_OPEN_DOCUMENT` / `ACTION_CREATE_DOCUMENT` / `ACTION_GET_CONTENT`, `onTrimMemory`, `onRenderProcessGone` crash-loop guard (2-in-10s), TTS & SpeechRecognizer, App Shortcuts intent routing. |
| `WebBridge.java` | `WebViewClient` hosting `WebViewAssetLoader` at `https://appassets.androidplatform.net/` with forced `application/wasm` & `text/javascript` MIME types, `/__ob__/migrate/` handler, 404 block for all external hosts, and legacy `wordcraft://` URL command router. |
| `ObNative.java` | `@JavascriptInterface` bridge exposing **25 methods**: `setBackIntercept`, `readChunk`, `releaseReadToken`, `beginSave`, `writeChunk`, `endSave`, `shareFile`, `clipboardSet`, `clipboardGet`, `startDictation`, `ttsSpeak`, `ttsStop`, `showToast`, `isMigrationDone`, `beginMigrationItem`, `writeMigrationChunk`, `endMigrationItem`, `saveMigrationSettings`, `completeMigrationExport`, `cleanupMigratedFiles`, `reportMigrationError`, `getRecentFilesJson`, `removeRecentUri`, `openDocument`, `openPersistedRecentUri`. |
| `ChunkSessionManager.java` | Streams files up to 512 MB between SAF URIs and JS in 512 KB base64 chunks via temporary staging files (avoids Android Binder IPC limits). |
| `RecentFilesManager.java` | Persisted 25-entry LRU SAF URI store with deduplication. |
| `MigrationManager.java` | Manages `filesDir/migration/` staging and `migration_done` idempotency marker. |
| `TtsSentenceSplitter.java` | Splits long document text into sentence-bounded chunks for Android `TextToSpeech`. |

---

## 3. Hub ↔ Editor Communication & Persistence

- **Origin-Pinned `postMessage` (`location.origin`):**
  - Hub → Engine: `ob:tab-activated`, `ob:hibernated`, `ob:set-app-theme` (`light` | `dark`), `ob:dictation-result`.
  - Engine → Hub: `ob:doc-dirty`, `ob:project-saved`, `ob:clipboard-sync`, `ob:context-bar-state`, `ob:open-shortcuts-modal`, `ob:vector-pdf-ready`.
- **Persistence Layers:**
  - **Web IndexedDB (`ob_projects`, `ob_autosave`)**: Stores user projects, binary document bytes, tags, pinned/favorites, timestamps.
  - **Web `localStorage`**: Stores `officebreak.autosave`, `officebreak.reduceGlassEffects`, `officebreak.theme.{doc,slide,eclipse}`, `wordcraft.ui`, `gridcraft.ui`.
  - **Native `filesDir`**: `RecentFilesManager` JSON, `MigrationManager` marker; `cache/share/` for `FileProvider` sharing.
- **Molten Silica & WebGL Integration:**
  - Hub (`index.html` + `molten-motion.js`): `T1b` (`blur(8px)`) on sidebar/topbar/suite bar, `T1c` (`blur(16px)` + `squircle`) on modals (`<= 3` live `backdrop-filter` budget), `T1a` clear-glass cards/rows (`9px` radius), `T0` Solid accessibility fallback (`ms-reduce-effects` / `prefers-reduced-motion`).
  - Engines: Opaque WebGL2 `<canvas>` (`egui`/`eframe` demand-driven via `wakeEframeAnimationFrame` / `triggerEframeRepaint`) with `webglcontextlost`/`webglcontextrestored` recovery. AMOLED mode removed per owner directive.

---

## 4. Existing Automated Test Coverage
- `node tests/run_js_tests.js` (**12/12 passing**): 40 MB chunk read/save SHA-256 round-trip, save toasts, Back intercept, dictation routing, memory-pressure unloading, origin pinning, migration idempotency, startup telemetry, touch/long-press, persisted recent URIs, App Shortcuts.
- `node scripts/test_v264_regression.js` (**18/18 passing**): Unbounded multi-tab registry, horizontal tab drag-reorder, hibernation, Doc Break Backspace/Delete/IME composition, Home delete confirmation modal.
- `node tests/test_molten_motion.js` (**5/5 passing**): Spring `dt` clamping, demand-driven scheduler start/auto-stop, pointer cancel recovery, visibility pause/resume, WebGL context restoration.
- `OfficeBreakUnitTest.java` (**6/6 passing**, JUnit 4 on OpenJDK 17): Chunk writer round-trip, read boundary offsets, temp-file cleanup, TTS splitting, migration idempotency, recent files LRU.
