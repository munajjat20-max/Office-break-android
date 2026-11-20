# Office Break v3.0.0 (Pure Native Rust Android Suite)

Office Break is a 100% native, 100% offline Android 3-in-1 PC-level office suite compiling **Doc Break** (`wordcraft-ui-egui v0.18.1`), **Eclipse Break** (`gridcraft-ui-egui v0.19.1`), and **Slide Break** (`deckcraft-ui-egui v0.18.1`) into a single native `wgpu` binary (`libofficebreak_native.so`) with zero WebView and zero WebGL.

## Highlights
- **100% Native Rust + `wgpu`:** Full PC-level ribbons, formulas, layout, and slide editing rendered natively via `OfficeBreakActivity` (`android.app.NativeActivity`).
- **Native Android SAF File Open/Save & Open-With:** Direct JNI bridge (`android_saf_bridge.rs`) wired to WordCraft, GridCraft, and DeckCraft `Services` for `.docx`, `.xlsx`, `.pptx`, `.odt`, `.ods`, `.odp`, `.csv`, `.rtf`, `.md`, and images.
- **Shared Open-Source Font Library:** 24 authentic open-source fonts in `fonts/` (`fonts/manifest.json`, `FONTS-NOTICE.md`, `licenses/`) embedded into a unified `egui::FontDefinitions` covering all 14 custom font families across all three engines.
- **Zero `INTERNET` Permission:** Fully offline by design.

## Verification
- Font & Rust family audit: `python3 scripts/check_fonts.py`
- Android unit tests & APK build: GitHub Actions `.github/workflows/build.yml` (`cargo-ndk` + `gradle testDebugUnitTest lint assembleRelease`)
