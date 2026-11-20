# Office Break v2.6.7 — Verification & Release Report (`REPORT.md`)

**Version:** `2.6.7` (`versionCode 267`)  
**Scope:** Unified Home + Shared Font Library + `.readFile` Fix + Native Rust `egui` Tofu Fix

## 1. Task & Sub-Task Status

| Task | Scope | Status | Evidence / Notes |
| --- | --- | --- | --- |
| **T0** | Repo audit, boot flow, tofu & `.readFile` root causes | **DONE** | `UNIFIED_AUDIT.md` written with exact file/line references and T0 baseline test results. |
| **T1** | Fix `Cannot read properties of undefined (reading 'readFile')` | **DONE** | Replaced unguarded `window.OfficeBreakAndroid.readFile(info)` in `index.html` with `obReadAndroidFileBytes(info)` (bridge -> parent bridge -> inline bytes/base64 -> direct `ObNative.readChunk` fallback -> clean error). Verified with `tests/test_readfile_open.js` (3/3 PASS for `.docx`, `.xlsx`, `.pptx`). |
| **T2** | Unified Home (templates, backstage suppression, Home routing) | **PARTIAL (`[BLOCKED]` upstream Rust backstage)** | WebView Hub (`office-break-shared.js` `SUITE_TEMPLATES`) exposes all 18 templates/themes (Doc Break 5, Eclipse Break 4, Slide Break 9); engine HTMLs suppress backstage on boot and `index.html` handles `ob-go-home`. Native Rust `android_pc_suite.rs` boots all 3 apps directly in document view; removing the internal upstream `File -> Home` backstage tabs inside compiled `wordcraft-ui-egui` / `gridcraft-ui-egui` / `deckcraft-ui-egui` crates is **`[BLOCKED]`** without patching upstream Rust crate sources (cloned fresh in CI). |
| **T3 / F1** | Single `fonts/` folder + `fonts/manifest.json` | **DONE** | Purged 33 name-rewritten proprietary font copies + `OfficeBreak-Popular.ttc`; retained 24 authentic open-source fonts in `fonts/` indexed by `fonts/manifest.json`. |
| **T3 / F2** | Single shared font loader `ob-fonts.js` | **DONE** | Created `ob-fonts.js` (singleton session cache shared across hub and engine iframes, dynamic `@font-face` injection, `registerEngineFonts(api)`). Wired into `index.html`, `docbreak-engine.html`, `gridcraft-engine.html`, `deckcraft-engine.html`, and `android/app/build.gradle` `syncWebAssets`. |
| **T3 / F3** | Explicit `aliases` table (no renamed internals) | **DONE** | Added 20 explicit aliases in `fonts/manifest.json` including `Aptos -> Carlito` (`approximate: true`). Zero internal font `name` tables modified. *(Note: native upstream WordCraft `Aptos` warning badge resolution inside upstream `wordcraft-fonts` requires upstream crate support.)* |
| **T3 / F4** | Eliminate `□□□□` tofu boxes | **DONE (code) / `[DEVICE]` (visual)** | Fixed shared `egui::Context` font-family collision in `native/officebreak-rust/src/android_pc_suite.rs` via `build_unified_font_definitions()` + `ensure_unified_fonts()` covering all 14 custom `FontFamily::Name` keys (`medium`, `semibold`, `bold`, `ui`, `ui-bold`, `cell`, `cell-bold`, `cell-italic`, `cell-bold-italic`, `serif`, `mono`, `math`, `math-italic`, `math-bold`) plus `Proportional`/`Monospace`. Visual rendering on OnePlus Pad 3 requires `[DEVICE]` verification after CI build. |
| **T3 / F5** | Legal hygiene (`FONTS-NOTICE.md`, `NOTICE.md`, `licenses/`) | **DONE** | Updated `FONTS-NOTICE.md` and `NOTICE.md` with accurate 24-file open-source inventory, license paths (`licenses/OFL-1.1.txt`, `licenses/Apache-2.0.txt`, `licenses/AGPL-3.0-Font-Exception.txt`), and plain disclosure of non-metric-compatible approximate substitutes. |
| **T3 / F6** | Automated CI font guard `scripts/check_fonts.py` | **DONE** | Created `scripts/check_fonts.py` (`fontTools` real `cmap` glyph coverage, internal `name` table check, license check, alias check, Rust family check) and wired into `.github/workflows/build.yml`. |
| **T4** | Automated test & verification suite | **DONE (sandbox) / `[DEVICE]` (APK)** | All 5 automated sandbox suites passed (see Section 2). Headless Chromium skipped honestly (D-Bus timeout in sandbox, exit 124). Native Rust/Gradle APK build runs on GitHub Actions CI (sandbox has no outbound internet). |
| **T5** | Version bump `2.6.7` / `versionCode 267`, docs, packaging | **DONE** | Bumped `android/app/build.gradle`, `android-bridge.js`, `package.json`, `index.html`; updated `CHANGELOG.md`, `README.md`, `REPORT.md`; packaged `office-break-v2.6.7-patch.zip`. |

## 2. Exact Sandbox Verification Outputs

- `python3 scripts/check_fonts.py`:
  - **PASS** — `fontsChecked: 24`, `families: 12` (`C059`, `Caladea`, `Carlito`, `Inter`, `Liberation Mono`, `Liberation Sans`, `Liberation Serif`, `P052`, `Roboto`, `URW Bookman`, `URW Gothic`, `Z003`), `aliasesChecked: 20`, `rustFamiliesVerified: 14`.
- `node tests/run_js_tests.js`:
  - **PASS** — `version: "2.6.7"`, `allPassed: true` (12/12 tests passed).
- `node scripts/test_v264_regression.js`:
  - **PASS** — `ALL 18 AUTOMATED REGRESSION TESTS PASSED (0 FAILURES).`
- `node tests/test_molten_motion.js`:
  - **PASS** — `allPassed: true` (5/5 tests passed).
- `node tests/test_readfile_open.js`:
  - **PASS** — `allPassed: true` (3/3 scenarios: bridge loaded, bridge undefined with `ObNative` fallback, and missing bridge clean error for `.docx`, `.xlsx`, `.pptx`).
- `AndroidManifest.xml` check:
  - Verified **zero** `android.permission.INTERNET` permission.
- **Skipped / Environment Limits (Reported Honestly):**
  - Headless Chromium: blocked in sandbox (D-Bus socket timeout, exit 124) — skipped without faking.
  - Cargo NDK / Gradle APK compilation: sandbox has no outbound internet to fetch crates/Gradle plugins; verified via GitHub Actions `.github/workflows/build.yml` upon push.

## 3. `[DEVICE]` Verification Checklist (OnePlus Pad 3 after CI Build)

1. **`[DEVICE]` Native Rust PC Suite — Zero Tofu Boxes (`□□□□`):** Launch Office Break -> check Doc Break ribbon tabs, document title, and Share button -> tap **X Eclipse Break** and check ribbon, formula bar, column letters (`A, B, C`), row numbers (`1, 2, 3`), and sheet tab -> tap **P Slide Break** -> switch back to **W Doc Break** and **X Eclipse Break** and confirm every label remains readable with zero `□□□□` boxes.
2. **`[DEVICE]` Top Switcher Bar Legibility:** Confirm `A-`, `A+`, and `Keyboard` buttons in the top dark switcher bar are clearly visible and functional.
3. **`[DEVICE]` Opening `.docx`, `.xlsx`, `.pptx` from Android Files:** Open one `.docx`, one `.xlsx`, and one `.pptx` via Android file manager / "Open with Office Break" -> confirm no `Cannot read properties of undefined (reading 'readFile')` toast appears.
4. **`[DEVICE]` Offline Integrity:** Confirm the app launches and renders fonts cleanly with Wi-Fi and mobile data turned off.
