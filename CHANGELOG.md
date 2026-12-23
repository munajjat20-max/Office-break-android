## [3.7.2] — Audit fixes (device testing pending)

### Fixed
- `.doc` files are saved as `.docx`, and `.ppt` and `.odp` files as `.pptx`. The original stays in My documents. Before, `.doc` could not be saved and the others were written in a format other apps cannot open.
- A password on a text or RTF document now saves it as `.docx`, which can hold the password.
- Recovery copies are written before the app goes to the background.
- The app no longer freezes when Android rebuilds its screen, for example after a language change.
- Exporting, sharing and printing no longer use up memory.
- The Close Tab dialog always acts on the tab it was opened for.
- "New" shortcuts always create a new document.
- Reading a document no longer reports unsaved work.
- Several glass surfaces can be on screen at once. They used to share one set of values, so all of them took the last one's size and position.
- Opening an editor no longer changes the spacing on Home, which pushed the last sidebar items off screen.
- A new blank presentation no longer reports "no template blank".
- In spreadsheets, the Cut/Copy/Paste bar no longer covers the ribbon.
- Light seen through the glass now moves with the background instead of running on its own clock.

### Changed
- Files opened from another app are shown as copies, and saving a text file warns that formatting is not kept.
- Library versions are locked in `Cargo.lock`.
- On the Frost and Lens tiers, the Home sidebar and top bar float as glass, and cards, document rows, search and buttons are drawn by the glass shader. The top bar, tabs, dialogs and the Cut/Copy bar are glass over the editors too.
- The highlight flows like liquid to the item you pick: sidebar, tabs, template filters and Settings. Reduce Motion turns this off.
- Settings is split into General, Appearance, Editors, Fonts and About, with on/off switches. Editor size is only shown on phones, where it applies.
- The glass has a brighter rim, an inner glow and a lit lower edge. Page text no longer shows through dialogs.

### Installing
- Install over 3.7.1; your documents are kept. It is signed with the same release key.
- This version has not been tested on a real device yet, so back up important documents first.

## [3.7.1] — Touch scrolling fix

### Fixed
- Swiping to scroll a document no longer selects text, and the selection no longer stays stuck.

### Changed
- A tap now places the cursor when you lift your finger.
- To select by dragging, long-press first, then drag.

### Also new since 3.6.8
- Doc Break: WordCraft 0.18.1 → 0.19.1.
- Eclipse Break: GridCraft 0.19.1 → 0.20.0.
- Slide Break: DeckCraft 0.18.1 → 0.20.0.

### Installing
- Installs over an earlier release; your documents are kept.

## [3.7.0] — Engine update (compile and device testing pending)

### Changed
- Doc Break: WordCraft 0.18.1 → 0.19.1. Eclipse Break: GridCraft 0.19.1 → 0.20.0. Slide Break: DeckCraft 0.18.1 → 0.20.0.
- WordCraft 0.20 and later need the Android file, clipboard and print layer rewritten, so they are not included yet.

## [3.6.8] — Audit fixes (compile and device testing pending)

### Fixed
- Saving: documents are identified by ID, so saving, autosave and export act on the right tab. Saves are written safely, never replace another document with the same name, and report failures. A tab closes only after its file is saved.
- Autosave writes recovery copies after a pause in editing and when the app is paused, for documents, spreadsheets and slides.
- Eclipse Break workbooks have Save & Close, save to My documents, export (XLSX, PDF, CSV), sharing and printing, like the other editors.
- Tapping a spreadsheet cell brings up the keyboard, and the Cut/Copy/Paste bar no longer covers the Close Tab dialog.
- Phone editors are scaled to fit the screen, the top bar is level, and failed saves are reported.
- The library list has a backup and is rebuilt from the files if damaged. Recovery lists each document.
- Password protection is confirmed with a test save.
- Pending "save to device" files survive the app being restarted while the file picker is open.
- Copy to the Android clipboard, "Send to another app", font import and removal, and the terms screen.
- Large files are streamed with a limit based on free memory. System fonts load in the background, the Home animation stops when idle, and phone controls and screen insets are adjusted.

### Added
- After the terms are accepted, a Molten Silica panel offers to choose a save folder (also in Settings). Each save to My documents is copied there; if the file already exists you can overwrite it, save under your own file name, or cancel.

### Changed
- Debug builds use the application ID suffix `.debug`; the committed debug keystore is gone.
- Files from `file://` links are no longer accepted.
- The version is read from `native/officebreak-rust/Cargo.toml`.
- CI: engines are fetched by `scripts/fetch_engines.sh`, only the publish job can write to the repository, and tests and lint failures fail the run.
- Font license records corrected; license texts are shown in the app.

## [3.1.0] — Native Unified Home + Full PDF/Format Export & PrintManager

### Fixed
- **PDF & Multi-Format Export Bug:** Wired `WordServices::file_dialog` + `pick_save` (WordCraft), `GridServices::pick_save` (GridCraft), and `DeckServices::pick_save` (DeckCraft) to staged temporary export files that immediately trigger Android SAF `ACTION_CREATE_DOCUMENT`, fixing `.pdf` and all other export formats.
- **Native Printing:** Wired `WordServices::print_native` to `OfficeBreakActivity.printPdfBytes()` via Android `PrintManager`.

### Added
- **Native `egui` Unified Home (`unified_home.rs`):**
  - Default landing screen (`Home` tab) with dark-slate sidebar (`+ Create`, `My documents`, `Recent documents`, `Favorites`, `Recover`, `Suite Modules`, `Tags`, `Export & Print`, `Info & Protect`, `Options`, `About & Licenses`).
  - All 18 templates/themes (`Doc Break` 5, `Eclipse Break` 4, `Slide Break` 9) wired via `ControlRequest` and `gridcraft_engine::sample::build`.
  - Persistent local document library (`internal_data_path/library/`), auto-recovery snapshots, document properties & password encryption, and one-tap export to all formats.

## [3.0.0] — Pure Native Rust 3-in-1 PC Suite (Zero WebGL / Zero WebView)

### Removed
- Removed all 116.69 MB of legacy WebGL/WASM bundles (`wordcraft-web`, `gridcraft-web`, `deckcraft-web`), WebView HTML/JS wrappers, 7 legacy Java WebView classes (`MainActivity.java`, `WebBridge.java`, `ObNative.java`, `ChunkSessionManager.java`, `MigrationManager.java`, `RecentFilesManager.java`, `TtsSentenceSplitter.java`), `androidx.webkit`, and legacy Node.js WebView tests.

### Added
- **`OfficeBreakActivity.kt` + `OfficeBreakFileRouter.kt`:** Pure native `NativeActivity` subclass handling Android SAF Open/Save pickers (`ACTION_OPEN_DOCUMENT` / `ACTION_CREATE_DOCUMENT`), incoming "Open with Office Break" (`ACTION_VIEW` / `ACTION_EDIT`) intents, and Android app shortcuts.
- **`native/officebreak-rust/src/android_saf_bridge.rs`:** Native JNI bridge wiring `WordServices`, `GridServices`, and `DeckServices` (`open_async`, `pick_picture_async`, `inbox`, `download`) directly to Android SAF.
- **`OfficeBreakNativeUnitTest.kt`:** JUnit 4 tests for native extension routing and MIME mapping.

### Kept
- Unified `egui::FontDefinitions` (`android_pc_suite.rs`) fixing all `□□□□` tofu boxes across Doc Break, Eclipse Break, and Slide Break, backed by 24 authentic open-source fonts in `fonts/` verified by `scripts/check_fonts.py`.
- Zero `INTERNET` permission (100% offline).

# Changelog

## [2.6.7] — Unified Home + Shared Font Library

### Fixed
- **`.readFile` Open Crash (T1 / Problem C):** Replaced unguarded `window.OfficeBreakAndroid.readFile(info)` in `index.html` with resilient `obReadAndroidFileBytes(info)` supporting bridge, parent bridge, inline bytes/base64, and direct `ObNative.readChunk` fallback plus clean actionable error reporting. Added `tests/test_readfile_open.js` covering `.docx`, `.xlsx`, and `.pptx`.
- **Native Rust `□□□□` Tofu Boxes (T3 / F4):** Fixed the shared `egui::Context` font-family collision in `native/officebreak-rust/src/android_pc_suite.rs` by building and enforcing a unified `egui::FontDefinitions` registering all 14 custom `FontFamily::Name` keys used by WordCraft (`medium`, `semibold`), GridCraft (`ui`, `ui-bold`, `cell*`, `serif`, `mono`, `math*`), and DeckCraft (`bold`) from authentic bundled open-source fonts. Also improved top bar button text contrast (`A-`, `A+`, `Keyboard`).

### Added
- **Shared Font Library (T3 / F1–F6):**
  - Purged 33 name-rewritten proprietary impersonation font files and `OfficeBreak-Popular.ttc`; retained 24 authentic open-source fonts in `fonts/`.
  - Added machine-readable `fonts/manifest.json` with license metadata, roles, metric-compatibility tags, and explicit `aliases` (including `Aptos -> Carlito` marked `approximate: true`).
  - Added single shared font loader `ob-fonts.js` (cached per session across hub and all 3 engine iframes) and wired it into `index.html`, all 3 engine HTMLs, and `android/app/build.gradle` `syncWebAssets`.
  - Added `scripts/check_fonts.py` (`fontTools` real `cmap` glyph coverage, internal `name` table verification, license checks, and native Rust family checks) and wired it + `tests/test_readfile_open.js` into `.github/workflows/build.yml`.
- **Unified Home Routing & Audit (T0, T2):** Added `UNIFIED_AUDIT.md`, wired `ob-go-home` iframe-to-hub routing in `index.html`, and updated `FONTS-NOTICE.md`, `NOTICE.md`, `README.md`, and `REPORT.md`.

## [2.6.6] - 2026-11-20 (Molten Silica Edition)
### Added
- **MS-MOTION-001 Dynamic Animation System (`molten-motion.js`, `index.html`, `docs/MS_MOTION_AUDIT.md`, `tests/test_molten_motion.js`)**: Added demand-driven spring-damper press/release physics (`M2`/`M3`), 1:1 pointer tracking + specular/refraction highlights (`M4`/`M7`/`M8`), FLIP selection morphing (`M5`), trigger-origin modal expansion (`M6`), subtle CSS idle glint (`M1`), adaptive quality, `visibilitychange` pause/resume, `prefers-reduced-motion` / `T0` fallback, and WebGL2 context-loss/restore recovery.
- **Full Molten Silica UI (`index.html`)**: Applied ambient optical obsidian backdrop, `T1b` (`8px` blur) frost on sidebar/topbar/suite bar, `T1c` (`16px` blur + `squircle`) on modals, `T1a` clear-glass cards/rows/pills (`9px` radius), AMOLED compatibility, and **Reduce Glass Effects (`T0` Solid)** toggle in Settings.
- **Clean Side-by-Side Build**: Built directly from clean `v2.6.4` source with zero Glass Lab test pages, packaged as `com.storytold.officebreak.molten` (**Office Break Molten**) with its own RSA-4096 signing key.

## [2.6.2] - 2026-11-18
### Added
- **Engine Canvas Touch & Stylus Polish (`B1`)**: Added `pointercancel` and `touchcancel` stuck-drag recovery (`resetCanvasPointerStateOnCancel`) and capture-phase 500ms stationary long-press + two-finger tap + stylus barrel-button floating context mini-toolbar across `docbreak-engine.html`, `gridcraft-engine.html`, and `deckcraft-engine.html`.
- **Persisted SAF Recent Files (`B2`)**: Added `RecentFilesManager.java`, `ObNative` (`getRecentFilesJson`, `openPersistedRecentUri`, `removeRecentUri`), and `OfficeBreakAndroid` recent-file helpers with deduplication and 25-entry LRU persistence.
- **Android App Shortcuts (`B3`)**: Added `res/xml/shortcuts.xml` (`new_doc`, `new_sheet`, `new_slide`, `open_file`), `<meta-data android:name="android.app.shortcuts" android:resource="@xml/shortcuts" />` in `AndroidManifest.xml`, and `window.onAndroidAppShortcut` routing in `MainActivity.java` and `index.html`.

## [2.6.0] - 2026-11-18
### Added
- **HTTPS Asset-Loader Origin (`O1`)**: Migrated main WebView origin from `file://` to `https://appassets.androidplatform.net/` via `androidx.webkit.WebViewAssetLoader` with a custom wrapping handler that forces `application/wasm` for `.wasm`, `text/javascript` for `.js`, adds `Cache-Control` headers, and returns `404 Not Found` for any external host.
- **Origin-Pinned Messaging & Protocol Cleanup (`O2`)**: Replaced all 24 `window.location.protocol === "file:"` checks across `index.html`, `docbreak-engine.html`, `gridcraft-engine.html`, `deckcraft-engine.html`, and `android-bridge.js` with `window.OfficeBreakAndroid.isAndroid`, pinned `postMessage` target origins to `location.origin`, and verified `event.origin` on receive.
- **Automated `file://` to `https://` IndexedDB/localStorage Migration Bridge (`O3`, `O7`)**: Added `migrate.html`, `MigrationManager.java`, and `/__ob__/migrate/<name>` to stream existing projects and settings from the legacy `file://` origin into `filesDir/migration/`, import them into the `https://appassets.androidplatform.net` stores on first launch, delete temporary migration files, and enforce `migration_done` idempotency so migration never runs twice.
- **Main WebView File-Access Lockdown (`O4`)**: Flipped `setAllowFileAccess(false)` and `setAllowFileAccessFromFileURLs(false)` on the main WebView.
- **Startup Performance Telemetry (`O5`)**: Added `window.__obStartupMetrics` (`hubInteractiveMs` and `firstEngineReadyMs`) using `performance.now()` and enabled `WebAssembly.compileStreaming` over the `https://` origin.

## [2.5.4] - 2026-11-18
### Added
- **Standard Gradle Build System & GitHub Actions CI (`T1.1`–`T1.4`)**: Added full Android Gradle project (`compileSdk 36`, `targetSdk 36`, `minSdk 29`, `versionCode 254`, `versionName "2.5.4"`) with `syncWebAssets` Gradle task and `.github/workflows/build.yml` automated test, lint, and signed release workflow.
- **Native Bridge (`ObNative` & `android-bridge.js`, `N5`–`N10`, `N12`)**:
  - Chunked file-open token registry (`ObNative.readChunk`, up to 512 KB per call, supporting files up to 512 MB without 32 MB truncation or full-file Base64 URL strings) and `OpenableColumns.DISPLAY_NAME` resolution (fixing `msf:1234` filenames).
  - Atomic chunked file-save sessions (`ObNative.beginSave`, `writeChunk`, `endSave`) writing to a temporary file before copying via `openOutputStream(uri, "wt")` with persisted SAF URI support (`takePersistableUriPermission`).
  - True Android Share Sheet integration (`ObNative.shareFile` via `androidx.core.content.FileProvider` exposing `cache/share/`).
  - Native clipboard bridge (`ObNative.clipboardSet` / `clipboardGet`), native SpeechRecognizer dictation (`RecognizerIntent.ACTION_RECOGNIZE_SPEECH`), and sentence-split TextToSpeech read-aloud (`TtsSentenceSplitter`).
- **WebView Lifecycle, Crash Recovery & Memory Control (`N2`, `N3`, `N11`, `N13`, `N14`)**:
  - Added `OnBackPressedCallback` synchronized with JS `ObNative.setBackIntercept(boolean)` and boolean return values from `window.wbOnAndroidBackPressed()`.
  - Added `onRenderProcessGone` crash recovery with a 2-in-10s crash-loop guard dialog, `onTrimMemory` tab unloading (`window.__obOnMemoryPressure`), and `navigator.deviceMemory`-based mounted-tab limits (`>=8 GB -> 5`, `>=4 GB -> 3`, else `2`).
  - Hardened `WebSettings` (`setAllowContentAccess(false)`, `setAllowUniversalAccessFromFileURLs(false)`, `setMixedContentMode(MIXED_CONTENT_NEVER_ALLOW)`, `setSupportZoom(false)`).
- **Font Licensing & Attribution Transparency (`C1`–`C3`)**: Added `FONTS-NOTICE.md` and `licenses/` (`OFL-1.1.txt`, `Apache-2.0.txt`, `AGPL-3.0-Font-Exception.txt`, `Bitstream-Vera-DejaVu.txt`), updated `NOTICE.md` and `README.md`, and unified version display (`2.5.4`).

## [2.5.3] - 2026-11-17
- Hardened APK signing block (v2 + v3 4096-bit RSA under `CN=Zenithal`) and uncompressed 4-byte aligned `classes.dex`.
