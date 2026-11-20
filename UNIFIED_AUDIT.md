# Office Break v2.6.7 — Unified Audit (`UNIFIED_AUDIT.md`)

## 1. Repository Layout & Boot Flow

- **Repo root** (`/`) holds the WebView hub (`index.html`), shared JS (`android-bridge.js`, `office-break-shared.js`, `molten-motion.js`), three WASM engine wrappers (`docbreak-engine.html`, `gridcraft-engine.html`, `deckcraft-engine.html`) plus compiled WASM/JS bundles (`wordcraft-web-*.{js,wasm}`, `gridcraft-web-*.{js,wasm}`, `deckcraft-web-*.{js,wasm}`), `fonts/`, `licenses/`, `tests/`, and `scripts/`.
- **Native Rust 3-in-1 PC Suite** (`native/officebreak-rust/src/android_pc_suite.rs`): compiles `wordcraft-ui-egui v0.18.1`, `gridcraft-ui-egui v0.19.1`, and `deckcraft-ui-egui v0.18.1` with `eframe 0.37` + `wgpu 30` + `android-activity 0.6` into `libofficebreak_native.so`.
- **Android entrypoints** (`android/app/src/main/AndroidManifest.xml`):
  - `android.app.NativeActivity` (`MAIN`/`LAUNCHER`, `lib_name=officebreak_native`) — boots `OfficeBreakPcSuite` directly into the 3-in-1 native Rust PC suite.
  - `com.storytold.officebreak.MainActivity` (`VIEW`/`EDIT` document intents) — boots WebView hub at `https://appassets.androidplatform.net/assets/public/index.html` served offline via `WebBridge.java` (`WebViewAssetLoader`), with `ObNative` JS interface and `android-bridge.js` facade.
  - `com.storytold.officebreak.nativeui.NativeShellActivity` — coexisting Jetpack Compose hub (not exported).
- **Asset sync** (`android/app/build.gradle`): `syncWebAssets` copies root web assets, `fonts/**`, `licenses/**`, and notice files into `android/app/src/main/assets/public/` before `preBuild`. No `INTERNET` permission is declared in `AndroidManifest.xml`.

## 2. Root Cause of `□□□□` Tofu Boxes & Font Architecture

### A. Native Rust 3-in-1 PC Suite (`native/officebreak-rust/src/android_pc_suite.rs`)
- **Verified root cause of screenshots `313488.jpg`–`313494.jpg`**: All three native apps (`WordApp`, `SheetApp`, `SlideApp`) share a single `egui::Context`, but each upstream crate overwrites the entire `FontDefinitions` table via `ctx.set_fonts(...)` on its first frame with incompatible custom `FontFamily::Name(...)` keys:
  - **WordCraft** (`wordcraft-0.18.1/crates/ui-egui/src/theme.rs:587-588`): registers `FontFamily::Name("medium")` and `"semibold"` (used for ribbon tabs, document title, Share button) plus `Proportional`/`Monospace`.
  - **GridCraft** (`gridcraft-0.19.1/crates/ui-egui/src/theme/font_setup.rs:42-63`): registers `"ui"`, `"ui-bold"`, `"cell"`, `"cell-bold"`, `"cell-italic"`, `"cell-bold-italic"`, `"serif"`, `"mono"`, `"math"`, `"math-italic"`, `"math-bold"`.
  - **DeckCraft** (`deckcraft-0.18.1/crates/ui-egui/src/theme.rs:182-216`): registers `"bold"` plus `Proportional`/`Monospace`.
- When `SlideApp` runs `ctx.set_fonts(...)` last, it wipes out WordCraft's `"medium"`/`"semibold"` (leaving `Proportional` labels intact while tabs/title/Share turn into `□□□□`) and wipes out all of GridCraft's `"ui"`/`"cell"` families (turning every Eclipse Break label and header into `□□□□`), while Slide Break renders cleanly. Because each sub-app caches its theme-applied flag, switching back never restores its families.

### B. WebView Fonts & Legal Hygiene (`fonts/`, `docbreak-engine.html`, `gridcraft-engine.html`, `deckcraft-engine.html`)
- `fonts/` currently contains 56 files: **23 authentic open-source font files** (`LiberationSans`, `LiberationSerif`, `LiberationMono`, `Carlito`, `Caladea`, `Inter`, `Roboto`, `P052`, `C059`, `URWBookman`, `URWGothic`, `Z003`) plus **33 name-rewritten copies** (`Arial-*`, `TimesNewRoman-*`, `CourierNew-*`, `Consolas-*`, `Georgia-*`, `Garamond-*`, `Helvetica-*`, `Impact-*`, `PalatinoLinotype-*`, `BookmanOldStyle-*`, `SegoeUI-*`, `Tahoma-*`, `TrebuchetMS-*`, `Verdana-*`, and `OfficeBreak-Popular.ttc` with 43 faces) whose internal `name` tables impersonate proprietary Microsoft/commercial font names.
- All three engine HTMLs duplicate 55 hardcoded `@font-face` rules (lines 126–195) and independently fetch `./fonts/OfficeBreak-Popular.ttc` via `font.add`.
- **v2.6.7 fix**: Remove all name-rewritten font files and `OfficeBreak-Popular.ttc`; keep only authentic open-source originals with untouched internal names; introduce `fonts/manifest.json` (with explicit `aliases` including `Aptos -> Carlito` marked `approximate: true`) and single shared loader `ob-fonts.js`; enforce a unified merged `FontDefinitions` in `android_pc_suite.rs` covering all custom families of all 3 apps.

## 3. Root Cause of `.readFile` Error (Screenshot `313243.jpg`)

- **Error**: `Error opening file: Cannot read properties of undefined (reading 'readFile')`.
- **Call site**: `index.html:5408` inside `window.onAndroidFileOpenedV2`:
  ```js
  const bytes = await window.OfficeBreakAndroid.readFile(info);
  ```
- **Root cause**: Unlike line 5393 immediately above it (which guards `window.OfficeBreakAndroid && typeof window.OfficeBreakAndroid.recordRecentFile === "function"`), line 5408 dereferences `window.OfficeBreakAndroid.readFile` unconditionally. If `onAndroidFileOpenedV2` is invoked by `MainActivity.java:524` when `window.OfficeBreakAndroid` is unavailable (e.g., race before `android-bridge.js` finishes executing, script load failure, or external invocation without bridge init), it throws a raw `TypeError` caught at line 5421 and toasted to the user. Furthermore, `index.html` has no direct fallback to `window.ObNative.readChunk` or inline `info.base64`/`info.bytes` payload when `OfficeBreakAndroid` is absent.

## 4. Backstage / Home Surfaces & Templates

- **WebView Hub** (`office-break-shared.js:492850` `SUITE_TEMPLATES`, rendered at `index.html:5002-5050`): already exposes all 18 templates/themes across Doc Break (5), Eclipse Break (4: Blank Workbook, Household Budget, Quarterly Sales Dashboard, Gradebook), and Slide Break (9: Blank Presentation, DeckCraft, Harbor, Ember, Meadow, Nocturne, Briefing, Lesson, Pitch). All three engine HTMLs already force `prefs.backstage = false`, execute `ui.backstage { value: false }`, and remove `app.home` from the QAT.
- **Native Rust PC Suite** (`android_pc_suite.rs`): currently exposes the 3 upstream apps directly, where tapping `File` opens each app's upstream backstage (`WordCraft` blue backstage, `GridCraft` green backstage, `DeckCraft` start page). Suppressing/redirecting upstream backstage menus inside compiled upstream crates without patching upstream Rust sources is `[BLOCKED]` at the crate boundary unless upstream crates are patched; however, `android_pc_suite.rs` can ensure all 3 apps boot directly in document view and provide a unified Home/Templates/File strip in the top suite bar.

## 5. Existing Automated Tests (T0 Baseline)

All existing Node.js tests pass at baseline:
- `node tests/run_js_tests.js`: **12/12 PASS** (40 MB chunk read/save SHA-256, save callbacks, back intercept, dictation, memory pressure, origin pinning, migration, telemetry, touch/long-press, recent SAF URIs, app shortcuts).
- `node scripts/test_v264_regression.js`: **18/18 PASS** (tab management, Doc Break backspace/delete IME, delete confirmation dialog).
- `node tests/test_molten_motion.js`: **5/5 PASS** (spring stability, scheduler, pointer tracking, visibility pause, static wiring).
- Headless Chromium is unavailable in this sandbox (D-Bus timeout, exit 124) and will be reported honestly as skipped.
