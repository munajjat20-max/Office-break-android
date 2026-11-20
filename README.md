# Office Break v2.6.7

**Office Break** (`com.storytold.officebreak`, developed by **Zenithal**) is an offline-first, AMOLED True-Black (`#000000`) 3-in-1 Android & WebAssembly Office Suite combining:

1. **Doc Break** (`.docx`, `.doc`, `.odt`, `.rtf`, `.md`, `.txt`) — Powered by **WordCraft `0.18.1`** (`wordcraft-web-bc9cdbc0b42827ee_bg.wasm`)
2. **Eclipse Break** (`.xlsx`, `.xls`, `.csv`, `.tsv`, `.ods`) — Powered by **GridCraft `0.19.1`** (`gridcraft-web-fdc723373f2aa0d8_bg.wasm`)
3. **Slide Break** (`.pptx`, `.ppt`, `.odp`) — Powered by **DeckCraft `0.18.1`** (`deckcraft-web-f863e8c546b80fd1_bg.wasm`)

## Architecture & Single Source of Truth
- **Web Assets (Repo Root)**: `index.html` (Unified Hub & Multi-Tab Shell), `android-bridge.js` (`window.OfficeBreakAndroid` bridge facade), `office-break-shared.js`, `docbreak-engine.html`, `gridcraft-engine.html`, and `deckcraft-engine.html`. During Gradle builds, the `syncWebAssets` task automatically copies these files into `android/app/src/main/assets/public/`.
- **Android Native Shell (`android/app/src/main/java/com/storytold/officebreak/`)**:
  - `MainActivity.java`: Hosts the hardened `WebView` inside an inset-padded `FrameLayout`, manages `OnBackPressedCallback`, `onNewIntent` file routing, `onTrimMemory`, chunked SAF file open/save, `FileProvider` sharing, `SpeechRecognizer`, and `TextToSpeech`.
  - `WebBridge.java`: Handles legacy `wordcraft://` commands, enforces URL allowlisting, and recovers from WebView renderer termination (`onRenderProcessGone`).
  - `ObNative.java`, `ChunkSessionManager.java`, `TtsSentenceSplitter.java`: `@JavascriptInterface` methods and JUnit-tested chunk/TTS helpers.
- **Deprecated Offline Packager (`scripts/apk_compiler.py`)**: Retained only as an emergency offline fallback packager when Android SDK/Gradle is unavailable. Use the standard Gradle build or GitHub Actions CI below for all production builds.

## Building & Signing (Gradle + GitHub Actions CI)

### Local Gradle Build
> **Gradle Wrapper Note (`G1`)**: `android/gradlew` and `android/gradlew.bat` are intentionally omitted so no stub scripts exist in the repository. Run `gradle wrapper --gradle-version 8.11.1` locally to generate a real wrapper.

Requires JDK 17 and Android SDK (`compileSdk 36`, `build-tools 36.0.0`):
```bash
cd android
export OB_KEYSTORE_PATH="/path/to/zenithal-release-keystore.p12"
export OB_KEYSTORE_PASSWORD="your_keystore_password"
export OB_KEY_ALIAS="zenithal"
export OB_KEY_PASSWORD="your_key_password"
./gradlew testDebugUnitTest lint assembleRelease
```

### GitHub Actions CI (`.github/workflows/build.yml`)
1. Encode your backup PKCS#12 keystore in base64:
   ```bash
   base64 -w 0 zenithal-release-keystore.p12
   ```
2. In your GitHub repository, open **Settings → Secrets and variables → Actions** and add:
   - `OB_KEYSTORE_B64`: Base64-encoded `.p12` file
   - `OB_KEYSTORE_PASSWORD`: Keystore password
   - `OB_KEY_ALIAS`: `zenithal`
   - `OB_KEY_PASSWORD`: Key password
3. Ensure `signing/expected-cert-sha256.txt` contains your signing certificate's lowercase SHA-256 hex digest. Pushing to `main` or tagging `v*` runs unit tests, lint, builds the release APK, verifies the signing certificate SHA-256 via `apksigner verify --print-certs`, and uploads `OfficeBreak-v2_5_4.apk` as a build artifact.

## Font Attribution & Licenses
Office Break bundles open-source fonts in `fonts/` and `fonts/OfficeBreak-Popular.ttc` under the SIL Open Font License 1.1, Apache License 2.0, GNU AGPL v3.0 with Font Exception (URW++ Base35), and Bitstream Vera / DejaVu licenses. Only Liberation Sans/Serif/Mono, Carlito, Caladea, Nimbus Sans, and P052 are metric-compatible with the desktop font names they substitute; see [`FONTS-NOTICE.md`](./FONTS-NOTICE.md) and [`NOTICE.md`](./NOTICE.md) for the complete font table and license texts in `licenses/`.

## Shared Font Library (v2.6.7)

Office Break bundles 24 authentic open-source font files in `fonts/` indexed by `fonts/manifest.json` and loaded once per session via `ob-fonts.js` (WebView) and `build_unified_font_definitions()` in `native/officebreak-rust/src/android_pc_suite.rs` (native Rust PC suite). Run `python3 scripts/check_fonts.py` to audit font metadata, licenses, and glyph coverage.
