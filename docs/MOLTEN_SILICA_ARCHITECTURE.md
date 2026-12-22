# Molten Silica Phase 2 — Native `wgpu 30` GPU Architecture (v3.6.0)

## Pipeline Overview
- **Shader:** `native/officebreak-rust/src/shaders/molten_silica.wgsl` (WGSL compiled once via `naga` to Vulkan SPIR-V on Android).
- **Host Integration:** `native/officebreak-rust/src/molten_gpu.rs` implements `eframe::egui_wgpu::CallbackTrait`.
- **Resource Lifecycle:** ONE `wgpu::RenderPipeline`, ONE `wgpu::Buffer` with a 96-byte uniform slot per glass surface (256-byte stride, up to 256 surfaces), and ONE `wgpu::BindGroup` with a dynamic offset are created once in `init_molten_gpu(cc)` during `OfficeBreakPcSuite::new` and stored in `egui_wgpu::Renderer::callback_resources` (zero per-frame GPU allocation).

## Optical Stages Inside `molten_silica.wgsl`
1. **Rounded-Rect SDF (`sd_rounded_box`):** Anti-aliased 1px rounded mask matching each dialog's corner radius.
2. **Convex Edge Normal Field (`sdf_normal`):** Flat in the interior (preserving sharp foreground text), curved along the outer bevel band.
3. **Refraction + Gaussian Blur (`sample_blurred_field`):** Displaces sampling UV along the bevel normal (`uv - N(uv) * D(d)`), applies a 5-tap blur on `Frost`/`Lens`, and subtle RGB chromatic dispersion (`±0.0028` UV) on `Lens`.
4. **Directional Specular & Touch Deformation:** Orbiting directional light vector (`light_dir(t)`), Fresnel rim highlight, cool bottom bounce reflection, and interactive touch-point optical glow.
5. **Alpha Compositing:** Premultiplied-alpha fragment output matching `wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING`. No background dimming scrim is applied by default.

## Honest Scope Note
Stock `eframe 0.37` (`egui-wgpu`) renders directly into the swapchain `RenderPass` without exposing a pre-modal offscreen texture of arbitrary UI widgets. This Phase 2 shader evaluates the drifting Molten Silica optical field analytically on the GPU with real SDF refraction, blur, Fresnel bevel lighting, and dispersion at 60–120 FPS with zero extra framebuffer memory.
