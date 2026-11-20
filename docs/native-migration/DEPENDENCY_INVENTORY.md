# Office Break — Dependency & License Inventory (`ZEN-AUDIT-001`)

## 1. Android / Gradle Dependencies (`android/app/build.gradle`)
- **Build Toolchain:** Java 17 (`sourceCompatibility` / `targetCompatibility` `JavaVersion.VERSION_17`), `compileSdk 36`, `targetSdk 36`, `minSdk 29`.
- **AndroidX Runtime Libraries:**
  - `androidx.webkit:webkit:1.12.1` (Apache-2.0) — `WebViewAssetLoader`.
  - `androidx.activity:activity:1.9.3` (Apache-2.0) — `OnBackPressedCallback`.
  - `androidx.core:core:1.15.0` (Apache-2.0) — `FileProvider`, `WindowInsetsCompat`, `WindowCompat`.
- **Test Dependencies:**
  - `junit:junit:4.13.2` (EPL-1.0).
- **Permissions (`AndroidManifest.xml`):** Zero runtime permissions, zero `INTERNET` permission (100% offline). Declares `<queries>` for `TTS_SERVICE` and `RECOGNIZE_SPEECH`.

## 2. Bundled ArtCraft WebAssembly Engines
| Engine | Bundled Version | Binary Size | License | Notice / Attribution Files |
| :--- | :--- | :--- | :--- | :--- |
| **WordCraft** (`wordcraft-web-bc9cdbc0b42827ee_bg.wasm`) | `0.18.1` | `60.99 MB` | Dual `MIT OR Apache-2.0` | `WORDCRAFT-LICENSE-MIT`, `WORDCRAFT-LICENSE-APACHE`, `NOTICE.md` |
| **GridCraft** (`gridcraft-web-fdc723373f2aa0d8_bg.wasm`) | `0.19.1` | `26.30 MB` | Dual `MIT OR Apache-2.0` | `GRIDCRAFT-LICENSE-MIT`, `GRIDCRAFT-LICENSE-APACHE`, `GRIDCRAFT-NOTICE` |
| **DeckCraft** (`deckcraft-web-f863e8c546b80fd1_bg.wasm`) | `0.18.1` | `33.16 MB` | Dual `MIT OR Apache-2.0` | `DECKCRAFT-LICENSE-MIT`, `DECKCRAFT-LICENSE-APACHE`, `DECKCRAFT-NOTICE` |

*Brand note:* Per upstream `LICENSE-brand.txt`, ArtCraft trademarks/logos are excluded from MIT/Apache-2.0; Office Break uses its own branding and must continue keeping upstream trademarks removed in native builds.

## 3. Bundled Fonts (`fonts/` & `licenses/`)
- **47 metric-compatible open-source font files** documented in `FONTS-NOTICE.md` (Carlito/Aptos/Calibri, Caladea/Cambria, Liberation, DejaVu, URW, Inter, Roboto, etc.).
- **License texts preserved in `licenses/`:** `OFL-1.1.txt`, `Apache-2.0.txt`, `AGPL-3.0-Font-Exception.txt`, `Bitstream-Vera-DejaVu.txt`.
- **Native migration requirement:** All 47 fonts must remain bundled in Android `assets/fonts/` (or `res/font/`) and registered with the native Rust font stores (`wordcraft-fonts` / `craft-ui::fonts`) so offline document layout stays metric-identical.

## 4. Planned Native Dependencies (Phase 1–3)
- **Phase 1 (Compose Shell):** Kotlin Gradle Plugin, Jetpack Compose BOM, `material3`, `navigation-compose`, `lifecycle-viewmodel-compose`, `kotlinx-coroutines-android`.
- **Phase 2 (Native Services):** `androidx.room` (metadata/favorites/tags/recents), `androidx.datastore:datastore-preferences` (settings).
- **Phase 3 (Rust Integration):** `cargo-ndk` + Android NDK (`arm64-v8a`, `armeabi-v7a`, `x86_64`) + JNI/UniFFI bindings against upstream `storytold/*` Rust engine crates.
