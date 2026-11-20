# Phase 3: Native Rust Engine Integration PoC (`ZEN-RUST-INTEGRATION-001`)

## Overview
Phase 3 establishes the end-to-end **Rust → `cargo-ndk` → JNI → Jetpack Compose** pipeline for Office Break Android (`v2.6.6`), proving native `.docx` parsing, editing, and saving on Android hardware with zero WebView and zero WASM overhead.

## Architecture
- **Rust Crate (`native/officebreak-rust/`)**:
  - Compiles to `libofficebreak_native.so` (`cdylib`) for `arm64-v8a`, `armeabi-v7a`, and `x86_64`.
  - Pure-Rust OOXML `.docx` parser and writer (`zip` with pure-Rust `deflate`, `quick-xml`, `serde_json`, `jni`).
  - Zero native C/OpenSSL cross-compilation dependencies for fast, deterministic GitHub Actions CI builds.
- **Kotlin JNI Bridge (`NativeRustBridge.kt`)**:
  - Safely loads `libofficebreak_native.so` with graceful fallback for JVM unit tests.
  - Exposes `getEngineInfo()`, `parseDocx(bytes)`, `buildDocx(doc)`, and `computeStats(doc)`.
- **Native Compose Doc Editor (`NativeDocEditorScreen.kt`)**:
  - Renders paragraphs natively with Android Gboard IME, H1/H2/Body styles, Bold/Italic toggles, Undo, live Rust word/char counts, and parse/save millisecond telemetry.
  - Includes a 1-tap **WebView** fallback button in the top bar to compare against the legacy WASM editor on the same document.

## Upstream WordCraft Integration Path
Once this JNI + `cargo-ndk` pipeline is validated green on CI and real devices, `native/officebreak-rust/src/docx.rs` provides the clean backend boundary where upstream [`storytold/wordcraft`](https://github.com/storytold/wordcraft) (`wordcraft-engine` + `wordcraft-docx` + `wordcraft-render`) crates can be linked directly behind the same JNI contract.
