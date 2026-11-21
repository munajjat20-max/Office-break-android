#![cfg(target_os = "android")]

//! Native `wgpu 30` WGSL Optical Glass Pipeline for Molten Silica Phase 2 (v3.6.0).
//!
//! Uses `eframe::egui_wgpu::CallbackTrait` with ONE persistent `wgpu::RenderPipeline` and ONE
//! reused 96-byte uniform buffer (zero per-frame GPU texture/pipeline allocation).

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu;
use egui::{PaintCallbackInfo, Rect, Ui};

use crate::molten_silica::{GlassMotion, SilicaMaterial, SilicaTier};

struct MoltenGpuPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

#[derive(Clone, Copy)]
struct MoltenUniforms {
    data: [f32; 24],
}

impl MoltenUniforms {
    fn to_bytes(&self) -> [u8; 96] {
        let mut out = [0u8; 96];
        for (i, val) in self.data.iter().enumerate() {
            let b = val.to_ne_bytes();
            let o = i * 4;
            out[o..o + 4].copy_from_slice(&b);
        }
        out
    }
}

struct MoltenGlassCallback {
    uniforms: MoltenUniforms,
}

impl CallbackTrait for MoltenGlassCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get::<MoltenGpuPipeline>() {
            let bytes = self.uniforms.to_bytes();
            queue.write_buffer(&res.uniform_buffer, 0, &bytes);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(res) = callback_resources.get::<MoltenGpuPipeline>() {
            render_pass.set_pipeline(&res.pipeline);
            render_pass.set_bind_group(0, &res.bind_group, &[]);
            render_pass.draw(0..6, 0..1);
        }
    }
}

/// Initializes the persistent `wgpu 30` Molten Silica optical glass pipeline once at startup.
pub fn init_molten_gpu(cc: &eframe::CreationContext<'_>) {
    let Some(render_state) = cc.wgpu_render_state.as_ref() else {
        return;
    };
    let device = &render_state.device;
    let target_format = render_state.target_format;

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("molten_silica_wgsl"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/molten_silica.wgsl").into()),
    });

    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("molten_silica_uniforms"),
        size: 96,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("molten_silica_bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("molten_silica_bg"),
        layout: &bind_group_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform_buffer.as_entire_binding(),
        }],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("molten_silica_pipeline_layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("molten_silica_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: 1,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    });

    render_state
        .renderer
        .write()
        .callback_resources
        .insert(MoltenGpuPipeline {
            pipeline,
            uniform_buffer,
            bind_group,
        });
}

/// Emits a `wgpu 30` optical glass shader pass behind a floating surface (`Frost` / `Lens` tiers).
pub fn paint_molten_gpu_surface(
    ui: &Ui,
    rect: Rect,
    mat: SilicaMaterial,
    motion: GlassMotion,
    tier: SilicaTier,
    reduce_motion: bool,
) {
    if !matches!(tier, SilicaTier::Frost | SilicaTier::Lens) {
        return;
    }
    if rect.width() < 20.0 || rect.height() < 20.0 || motion.opacity <= 0.02 {
        return;
    }

    let screen = ui.ctx().content_rect();
    let t = ui.ctx().input(|i| i.time) as f32;
    let pointer = ui.ctx().input(|i| i.pointer.latest_pos());
    let (px, py) = pointer.map(|p| (p.x, p.y)).unwrap_or((-1.0, -1.0));

    // Slowly orbiting directional light vector (6-second gentle cycle when motion is enabled)
    let angle = if reduce_motion {
        -0.75
    } else {
        -0.75 + 0.22 * (t * 0.95).sin()
    };
    let (lx, ly) = (angle.cos(), angle.sin());

    let tier_f = match tier {
        SilicaTier::Solid => 0.0,
        SilicaTier::Clear => 1.0,
        SilicaTier::Frost => 2.0,
        SilicaTier::Lens => 3.0,
    };

    let uniforms = MoltenUniforms {
        data: [
            // rect
            rect.min.x,
            rect.min.y,
            rect.width(),
            rect.height(),
            // screen_time_rad
            screen.width().max(1.0),
            screen.height().max(1.0),
            t,
            mat.corner_radius as f32,
            // optics
            mat.refraction,
            mat.blur_radius,
            mat.edge_strength * motion.edge_light,
            mat.highlight_strength * motion.edge_light,
            // tint
            mat.tint[0],
            mat.tint[1],
            mat.tint[2],
            mat.tint[3] * mat.opacity,
            // interaction
            px,
            py,
            tier_f,
            motion.opacity,
            // lighting
            lx,
            ly,
            if reduce_motion { 1.0 } else { 0.0 },
            0.0,
        ],
    };

    let cb = egui_wgpu::Callback::new_paint_callback(
        rect,
        MoltenGlassCallback { uniforms },
    );
    ui.painter().add(cb);
}
