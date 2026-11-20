# Office Break v2.6.4 — Bug Fix, Stability, Regression Testing & APK Build Report

- **Application**: Office Break (`com.storytold.officebreak`)
- **Version**: `v2.6.4` (`versionCode = 264`, `versionName = "2.6.4"`)
- **APK Filename**: `office-break-v2.6.4.apk` (also packaged in `office-break-v2.6.4-apk.zip`)
- **APK File Size**: `53,829,432` bytes (`51.34 MB`)
- **APK SHA-256**: `691e27b391b2c3eec755eaa27911d8057e0b75e789b5a1e7fa1a5496abf6c084`
- **Signing Identity**: `RELEASE` — Signed with existing `v2.6.3` release keystore (`android/keystore/zenithal-release-keystore.p12`, RSA-4096, Subject `CN=StoryTold Office Break, OU=Mobile Engineering, O=StoryTold, L=Kuala Lumpur, ST=WP, C=MY`, Certificate SHA-256 `c0f958bbb72fce4720765a2a348bf2f5ca4a36d037e0aa86e285d80b9b0dce18`). Installs directly as an in-place upgrade over `v2.6.3` without uninstalling.

## 1. Verification Status Matrix

| Bug / Requirement | `SOURCE MODIFIED` | `AUTOMATED TEST PASSED` | `GRADLE BUILD VERIFIED` | `ANDROID DEVICE VERIFIED` |
| :--- | :--- | :--- | :--- | :--- |
| **Bug A: Remove Three-Tab Limit & Add Smart Document Registry / Memory Management** | Yes (`index.html`) | Yes (`scripts/test_v264_regression.js` Suite A1–A3, A7 & JUnit 4 `OfficeBreakUnitTest`) | Offline VM lacks Gradle distribution (`UnknownHostException: services.gradle.org`); compiled directly via OpenJDK `javac 17.0.21` + 48-class DEX | Ready for physical tablet verification |
| **Bug B: Horizontal Tab Dragging & Rearrangement Isolated from Top-Right Toolbar** | Yes (`index.html`) | Yes (`scripts/test_v264_regression.js` Suite A4–A6) | Compiled & packaged into `assets/www/index.html` inside signed APK | Ready for physical tablet verification |
| **Bug C: Backspace & Delete Reliability in Doc Break (IME & Hardware Keyboards)** | Yes (`docbreak-engine.html`, `gridcraft-engine.html`, `deckcraft-engine.html`) | Yes (`scripts/test_v264_regression.js` Suite B1–B6) | Compiled & packaged into `assets/www/docbreak-engine.html` inside signed APK | Ready for physical tablet verification |
| **Bug D: Home Page File Deletion Confirmation Dialog (`DELETE FILE?`)** | Yes (`index.html`) | Yes (`scripts/test_v264_regression.js` Suite C1–C5) | Compiled & packaged into `assets/www/index.html` inside signed APK | Ready for physical tablet verification |

## 2. Root-Cause Analysis & Code Changes

### Bug A — Artificial Three-Tab Limit & Memory Management
- **Root Cause**: `openEditor()` in `index.html` read `maxMountedTabs = 3` and executed `while (window.__obMountedTabs.size >= maxMountedTabs)` to remove the oldest `<iframe>` and delete it from `window.__obMountedTabs`, closing the oldest open document tab whenever a 4th document was opened.
- **Fix**: Removed the 3-tab LRU eviction loop; added `window.__obOpenTabs` and `window.__obTabOrder` so every opened document has a stable unique ID independent of tab position; added `window.__obCheckMemoryHealth()` and `window.__obOnMemoryPressure(level)` to flush unsaved changes to IndexedDB and hibernate background iframes under critical memory pressure while keeping all tabs open in `#ob-open-tabs-strip`.

### Bug B — Horizontal Tab Dragging & Rearrangement Isolated from Top-Right Toolbar
- **Root Cause**: `renderMultiTabStrip()` in `index.html` attached only a basic `"click"` listener to `.ob-doc-tab-pill` elements.
- **Fix**: Implemented `attachTabPillDragAndClickHandlers()` and `tabDragState` inside `#ob-open-tabs-strip` (strictly inside `.ob-suite-bar-left`, isolated from `.ob-suite-bar-right`), with an `8px` horizontal drag threshold (`TAB_DRAG_THRESHOLD_PX = 8`), `setPointerCapture` / `releasePointerCapture`, `.ob-tab-dragging` visual feedback, live horizontal insertion (`reorderDraggedTabAtClientX`), edge auto-scrolling, `touch-action: pan-x`, and `.ob-tab-close-x` exclusion.

### Bug C — Backspace and Delete in Doc Break
- **Root Cause**: `getEffectiveImeValue(eData)` in `docbreak-engine.html` ignored `e.data === ""` during IME composition, resurrecting deleted characters; `Backspace` during active IME composition desynchronized `lastCompData`; and forward `Delete` (`keyCode === 46`, `deleteContentForward`, `deleteWordForward`) had no trailing character after `IME_SENTINEL` (`"  "`) and was unhandled on `window` `keydown`.
- **Fix**: Updated `getEffectiveImeValue(eData)` to accept empty-string composition updates; added `executeEditorDeleteAction(direction, opts)` handling single/held `Backspace`, single/held `Delete`, word deletion (`Ctrl+Backspace`/`Ctrl+Delete`/`deleteWordBackward`/`deleteWordForward`), and selection deletion across `docbreak-engine.html`, `gridcraft-engine.html`, and `deckcraft-engine.html`; and wired `text.backspace` / `text.delete` into `executeCraftAction()`.

### Bug D — Home Page File Deletion Confirmation Dialog
- **Root Cause**: Clicking the trash button in `renderFeed()` in `index.html` immediately called `Shared.deleteProjectAtomic(item.id)` without confirmation.
- **Fix**: Wired deletion to `window.obRequestDeleteProject(item.id)` displaying `#ob-delete-confirm-modal` (`DELETE FILE?`, complete filename with extension, formatted file size via `Shared.formatByteSize`, `CANCEL`, `OK`), with Android Back (`wbOnAndroidBackPressed`) and backdrop dismissal, double-tap lock (`inFlight`), metadata verification, and open-tab cleanup.

## 3. Verification Summary
- **Node.js Automated Regression Suite (`node scripts/test_v264_regression.js`)**: 18/18 tests passed (0 failures) across Suite A (A1–A7), Suite B (B1–B6), and Suite C (C1–C5).
- **JUnit 4 (`OfficeBreakUnitTest`)**: 6/6 tests passed (0 failures) on OpenJDK 17.0.21.
- **Exact `./gradlew` Command Attempted**: `./gradlew testDebugUnitTest assembleRelease` failed in this offline container with `java.net.UnknownHostException: services.gradle.org` because outbound internet is disabled and `gradle-8.11.1-bin.zip` / `gradle-9.8.2-bin.zip` are not cached locally.
- **Direct OpenJDK 17 + Dalvik DEX + Release Signing Build**: Compiled 48 `.class` files via `javac 17.0.21`, compiled `classes.dex` (82,972 bytes), packaged 95 APK entries, and signed `office-break-v2.6.4.apk` (`53,829,432` bytes, SHA-256 `691e27b391b2c3eec755eaa27911d8057e0b75e789b5a1e7fa1a5496abf6c084`) with `zenithal-release-keystore.p12`.
