# Upstream ArtCraft & Community Android Analysis (`ZEN-AUDIT-001`)

## 1. Official Upstream ArtCraft Repositories (`storytold`)

| Repository | Architecture & Crate Layering | License | Key Native Reuse Findings |
| :--- | :--- | :--- | :--- |
| **[`storytold/wordcraft`](https://github.com/storytold/wordcraft)** | Pure Rust Cargo workspace (`MSRV 1.95`, `edition 2024`) with strict enforced layering: `wordcraft-geom → wordcraft-doc → wordcraft-fonts / wordcraft-layout → wordcraft-docx / wordcraft-docbin / wordcraft-formats → wordcraft-render / wordcraft-pdf → wordcraft-engine → wordcraft-ui-egui`. Multiple frontends (`apps/wordcraft`, `apps/wordcraft-web`, `apps/wordcraft-cli`, `crates/mcp`) drive the exact same command catalog in `wordcraft-engine`. | `MIT OR Apache-2.0` | **High reusability.** Because `wordcraft-ui-egui` is cleanly separated from `wordcraft-engine` and `wordcraft-render`, Office Break can link the engine + layout + render crates directly via JNI/FFI without bundling `egui` or WebView. |
| **[`storytold/gridcraft`](https://github.com/storytold/gridcraft)** | Engine-first Cargo workspace enforced by `cargo xtask layers`. Explicitly separates the `egui` frontend crate so the UI can be swapped without touching the calculation/document engine. Copy-on-write workbooks, 500+ functions, command-driven engine. | `MIT OR Apache-2.0` | **High reusability.** Same engine-first command boundary as WordCraft; well-suited for a native Kotlin/Compose toolbar + native Rust grid viewport. |
| **[`storytold/deckcraft`](https://github.com/storytold/deckcraft)** | Pure Rust presentation app (`MIT OR Apache-2.0`), layered Cargo workspace with desktop (`wgpu`/`egui`) and WASM builds. | `MIT OR Apache-2.0` | **Reusable engine crates**, though no community Android reference exists yet (making it the right candidate to migrate last in Phase 4). |
| **[`storytold/craft-libs#198`](https://github.com/storytold/craft-libs/issues/198)** | Shared toolkit roadmap introducing `storytold/egui`, `storytold/winit`, `craft-ui` (`fonts`, `direction`), `craft-i18n`, `craft-keymap`, `craft-text`. | `MIT OR Apache-2.0` | Confirms upstream desktop UI relies on patched desktop `egui`/`winit` forks — reinforcing that Android mobile UX is better owned by Kotlin/Compose than raw desktop `egui`. |

---

## 2. Unofficial Community Android References (`artcraft-android`)

> **Important Distinction:** [`github.com/artcraft-android`](https://github.com/artcraft-android) is an **unofficial community organization** — not an official upstream ArtCraft (`storytold`) product.

- **[`artcraft-android/wordcraft-android`](https://github.com/artcraft-android/wordcraft-android)** (`MIT OR Apache-2.0`): Reuses the upstream **WordCraft Rust engine** paired with a **Kotlin / Jetpack Compose UI**.
- **[`artcraft-android/gridcraft-android`](https://github.com/artcraft-android/gridcraft-android)** (`MIT OR Apache-2.0`): Reuses the upstream **GridCraft Rust engine** paired with a **Kotlin / Jetpack Compose UI**; built in one Gradle invocation via **`cargo-ndk`** compiling Rust to `.so`, generating Kotlin bindings, and bundling open fonts (Carlito, Caladea, Liberation).
- **DeckCraft gap:** `artcraft-android` currently hosts 7 repositories (`wordcraft-android`, `gridcraft-android`, `pdfcraft-android`, `lightcraft-android`, `filmcraft-android`, `capcraft-android`, `procraft`) and has **no `deckcraft-android`** yet.

---

## 3. Architectural Comparison & Preliminary Recommendation (for Phase 3 Validation)

| Criterion | Option A: Native Rust/`egui` Surface (`winit`/`wgpu`) | Option B: Kotlin/Compose UI + Upstream Rust Engine (JNI / `cargo-ndk`) |
| :--- | :--- | :--- |
| **Upstream UI Reuse** | High (reuses `ui-egui` ribbon/dialogs), but desktop-sized hit targets require heavy touch/IME patches. | Reuses 100% of upstream Rust `doc`, `layout`, `render`, and `engine` command catalog; mobile UI built natively in Compose. |
| **Android Touch / IME / Accessibility** | Fragile (`winit` Android IME, Gboard composition, selection handles, and tablet split-keyboard require custom workarounds). | First-class native Android IME, Gboard, TalkBack, SAF, Back gestures, and tablet/phone adaptive layouts. |
| **Molten Silica Compatibility** | Cannot share Compose `RenderEffect` / AGSL chrome with Hub without duplicating shaders. | Unified native Molten Silica Compose design system across Hub, toolbars, modals, and editor chrome. |
| **Upstream Update Burden** | Tied to `storytold/egui` + `storytold/winit` fork churn. | Low-to-moderate: pins upstream `crates/*` engine/command APIs cleanly (proven viable by `artcraft-android/wordcraft-android` and `gridcraft-android`). |

**Preliminary Recommendation:** Adopt **Option B (Kotlin/Jetpack Compose UI + Upstream Rust Engine Crates via `cargo-ndk` + JNI)**, keeping the existing WebView WASM editors as a fallback provider during Phases 1–4 until each native editor passes the Phase 4 round-trip fidelity corpus.
