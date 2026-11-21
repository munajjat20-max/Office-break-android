# Molten Silica — Rust Glass Library Comparison (S0)

Evaluated against Office Break's actual dependency graph: patched `storytold/egui v0.37.0`, `eframe 0.37`, `wgpu 30.0.2`, `android-activity 0.6` (`NativeActivity`).

| Criterion | `egui_glass` (`0.1.5`) | `backdrop-blur-egui` (`0.1.0`) | `egui_shader_layers` (`0.2.0`) | Custom `ob_silica` / `molten_silica` |
|---|---|---|---|---|
| **Backdrop sampling** | LiveBackdrop (offscreen) | Grab-pass (`glow`) / own-loop (`wgpu`) | Re-renders underlying shapes offscreen | Full control (own-loop `wgpu 30` or `glow` grab-pass) |
| **Blur** | Yes | Yes (Dual-Kawase + Gaussian) | Yes (Dual-Kawase + Gaussian) | Implement Dual-Kawase WGSL/GLSL |
| **Refraction** | Yes | Limited focus | Yes (lens shader) | Implement SDF edge refraction WGSL/GLSL |
| **`wgpu 30` support** | No (`wgpu 29` / `egui 0.35`) | Own-loop only; older `egui` | Older `egui` | **Yes (native `wgpu 30` + `egui 0.37`)** |
| **`egui_glow` support** | Evaluate | Yes (older `egui`) | Yes (older `egui`) | **Yes (if switching `eframe` to `Glow`)** |
| **Animation** | External | External | External | Built-in via `egui::Context::animate_*` |
| **Version compatibility with `storytold/egui 0.37`** | **Incompatible** (version conflict) | **Incompatible** (version conflict) | **Incompatible** (version conflict) | **100% Compatible** |
| **Maintenance & license risk** | Young crate, version drift | Young (`0.1.0`), version drift | Young (`0.2.0`), non-replayable callback limits | Zero external dependency risk; MIT/Apache-2.0 |

## Recommendation
**Do not add `egui_glass`, `backdrop-blur-egui`, or `egui_shader_layers` as Cargo dependencies.** Office Break pins a patched `storytold/egui 0.37` + `wgpu 30` required by WordCraft, GridCraft, and DeckCraft; pulling any crate pinned to `egui 0.34–0.35` / `wgpu 29` will fail Cargo dependency resolution or duplicate `egui` types.

Use their documented algorithms (Dual-Kawase pyramid + SDF edge refraction + premultiplied alpha compositing + separated tint/blur/opacity dials) as references inside our own `molten_silica` / `ob_silica` implementation.
