# MS-MOTION-001 — Source Audit & Animation Architecture (`docs/MS_MOTION_AUDIT.md`)

**Authoritative Baseline:** Office Break `v2.6.6` Molten (`com.storytold.officebreak.molten`, built from clean `v2.6.4` source with zero Glass Lab test pages).

## 1. Phase A — Verified Rendering Architecture Audit

| Surface / System | File & Location | Rendering Layer | Animation Strategy |
| :--- | :--- | :--- | :--- |
| **Main Application Hub** (Sidebar, Workspace Topbar, Suite Bar, Template Cards, Document Rows, Filter Pills, Action Buttons, Modals, Tag Popover) | `index.html` (Molten Silica CSS block, modal functions at lines `4724`, `4985`, `5023`, `5512`) | **HTML / CSS DOM** (`<= 3` live `backdrop-filter` elements: `#ob-sidebar`, `.ob-workspace-topbar`/`.ob-suite-bar`, active `.ob-modal`) | `molten-motion.js`: demand-driven spring-damper physics (`transform` / CSS vars), FLIP selection morphing, trigger-origin modal expansion, pointer-tracked specular/refraction sheen. Zero `backdrop-filter` radius animation. |
| **Document Editors** (Ribbon, Menus, Document Page, Grid, Slide Canvas) | `docbreak-engine.html`, `deckcraft-engine.html`, `gridcraft-engine.html` | **Opaque Rust/WASM `egui`/`eframe` WebGL2 `<canvas>`** | **Do NOT** modify WASM binaries or apply CSS transforms to `<canvas>`. Internal editor controls are drawn inside WASM and cannot be individually animated from JS without Rust source changes. |
| **WebGL2 AMOLED Shader Hook** | `patchWebGL2ForAmoled(gl)` in `docbreak-engine.html`, `deckcraft-engine.html`, `gridcraft-engine.html` | **WebGL2 GLSL ES 3.00 fragment hook** (`u_amoled_mode`) | Preserved intact; added `webglcontextlost` / `webglcontextrestored` recovery so `gl.__wcAmoledPatched` and program uniform locations reset cleanly on context restoration. |
| **Demand-Driven Repaint** | `wakeEframeAnimationFrame()` (`line 753`), `triggerEframeRepaint()` (`line 785`), `window.wcTriggerRepaint` (`line 795`) | **Demand-driven `eframe` loop** | `eframe` sleeps when idle. Our HTML motion scheduler (`MoltenMotionEngine`) is strictly demand-driven and stops `requestAnimationFrame` the instant all springs settle, cooperating with Android WebView battery budgets. |

## 2. Phase B — Unified Motion State Model (`molten-motion.js`)
- **States (`M9`):** `idle`, `pressed`, `dragged`, `selected`, `expanded`, `closing`, `reduced-motion`.
- **Spring-Damper Integrator (`M2`, `M3`):** `a = (-k * (x - target) - c * v) / m` with `dt` clamped to `<= 0.032 s` (frame-rate independent, no 60 FPS assumption, stable across pauses).
- **Zero Idle JS Loop (`M1`):** Subtle idle optical drift uses a low-cost CSS `@keyframes ms-idle-glint` (`transform`/`opacity` only, 14s deterministic cycle, paused on `visibilitychange === "hidden"`, disabled in `prefers-reduced-motion` and `body.ms-reduce-effects`).
- **Adaptive Quality (`Phase E`):** Tracks rolling frame delta during active gestures; drops from `high` -> `balanced` -> `reduced` if frame time consistently exceeds `24 ms` without altering layout mid-gesture.
