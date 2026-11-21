// Molten Silica Phase 2 — Native wgpu 30 Optical Glass Shader (Office Break v3.6.0)
// Premultiplied-alpha output matching wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING.

struct Uniforms {
    // x, y = rect min (logical pts); z, w = rect size (logical pts)
    rect: vec4<f32>,
    // x, y = screen size (logical pts); z = time (sec); w = corner_radius (logical pts)
    screen_time_rad: vec4<f32>,
    // x = refraction (pts); y = blur_radius (pts); z = edge_strength; w = highlight_strength
    optics: vec4<f32>,
    // r, g, b, a = glass tint color (straight RGBA)
    tint: vec4<f32>,
    // x, y = pointer pos (logical pts, <0 if inactive); z = tier (1=Clear, 2=Frost, 3=Lens); w = presence (0..1)
    interaction: vec4<f32>,
    // x, y = normalized directional light vector; z = reduce_motion (0 or 1); w = reserved
    lighting: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    // Full-callback quad in NDC (-1..1), mapped cleanly by egui_wgpu's viewport to `u.rect`.
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
    );
    var uvs = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 0.0),
    );
    var out: VsOut;
    out.clip_pos = vec4<f32>(positions[vid], 0.0, 1.0);
    out.local_uv = uvs[vid];
    return out;
}

// Signed distance to rounded box centered at origin with half-extents b and corner radius r.
fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0, 0.0))) - r;
}

// Analytical gradient normal of the rounded-box SDF.
fn sdf_normal(p: vec2<f32>, b: vec2<f32>, r: f32) -> vec2<f32> {
    let e = 0.75;
    let dx = sd_rounded_box(p + vec2<f32>(e, 0.0), b, r) - sd_rounded_box(p - vec2<f32>(e, 0.0), b, r);
    let dy = sd_rounded_box(p + vec2<f32>(0.0, e), b, r) - sd_rounded_box(p - vec2<f32>(0.0, e), b, r);
    let g = vec2<f32>(dx, dy);
    let len = length(g);
    if (len < 0.0001) {
        return vec2<f32>(0.0, -1.0);
    }
    return g / len;
}

// Smooth Gaussian-like Molten Silica ambient light field evaluated at normalized screen UV (0..1).
fn sample_molten_field(suv: vec2<f32>, t: f32) -> vec3<f32> {
    var col = vec3<f32>(0.035, 0.055, 0.115);

    let c1 = vec2<f32>(0.14 + 0.045 * sin(t * 0.23), 0.16 + 0.04 * cos(t * 0.19));
    let d1 = length((suv - c1) * vec2<f32>(1.0, 0.75));
    col += vec3<f32>(0.145, 0.388, 0.922) * exp(-d1 * d1 * 6.5) * 0.42;

    let c2 = vec2<f32>(0.78 + 0.05 * cos(t * 0.17 + 1.2), 0.15 + 0.045 * sin(t * 0.21 + 0.6));
    let d2 = length((suv - c2) * vec2<f32>(1.0, 0.75));
    col += vec3<f32>(0.055, 0.647, 0.914) * exp(-d2 * d2 * 8.0) * 0.30;

    let c3 = vec2<f32>(0.83 + 0.04 * sin(t * 0.15 + 2.4), 0.85 + 0.04 * cos(t * 0.20 + 1.1));
    let d3 = length((suv - c3) * vec2<f32>(1.0, 0.75));
    col += vec3<f32>(0.486, 0.227, 0.929) * exp(-d3 * d3 * 6.0) * 0.34;

    let c4 = vec2<f32>(0.54 + 0.06 * cos(t * 0.18 + 3.1), 0.90 + 0.03 * sin(t * 0.26));
    let d4 = length((suv - c4) * vec2<f32>(1.0, 0.75));
    col += vec3<f32>(0.976, 0.451, 0.086) * exp(-d4 * d4 * 9.5) * 0.22;

    return col;
}

// 5-tap Dual-Kawase-style blur over the refracted field.
fn sample_blurred_field(suv: vec2<f32>, t: f32, blur_uv: f32) -> vec3<f32> {
    if (blur_uv <= 0.0005) {
        return sample_molten_field(suv, t);
    }
    let o = vec2<f32>(blur_uv, blur_uv);
    var acc = sample_molten_field(suv, t) * 0.36;
    acc += sample_molten_field(suv + vec2<f32>( o.x,  o.y), t) * 0.16;
    acc += sample_molten_field(suv + vec2<f32>(-o.x,  o.y), t) * 0.16;
    acc += sample_molten_field(suv + vec2<f32>( o.x, -o.y), t) * 0.16;
    acc += sample_molten_field(suv + vec2<f32>(-o.x, -o.y), t) * 0.16;
    return acc;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let size = max(u.rect.zw, vec2<f32>(1.0, 1.0));
    let half_size = size * 0.5;
    let local_pt = in.local_uv * size;
    let p = local_pt - half_size;
    let radius = min(u.screen_time_rad.w, min(half_size.x, half_size.y));

    let dist = sd_rounded_box(p, half_size, radius);
    // Crisp 1px anti-aliased rounded mask
    let mask = 1.0 - smoothstep(-0.75, 0.75, dist);
    if (mask <= 0.001) {
        discard;
    }

    let t = select(u.screen_time_rad.z, 0.0, u.lighting.z > 0.5);
    let tier = u.interaction.z;
    let presence = clamp(u.interaction.w, 0.0, 1.0);

    // Edge bevel band: 0 in center (text stays distortion-free), rises smoothly near perimeter.
    let bevel_width = clamp(u.optics.x * 5.5, 6.0, 26.0);
    let edge_factor = smoothstep(-bevel_width, 0.0, dist);
    let n2 = sdf_normal(p, half_size, radius);

    // Convex edge refraction displacement in normalized screen UV
    let screen_sz = max(u.screen_time_rad.xy, vec2<f32>(1.0, 1.0));
    let screen_pt = u.rect.xy + local_pt;
    let base_suv = screen_pt / screen_sz;
    let disp_pts = n2 * (u.optics.x * edge_factor * edge_factor);
    let refracted_suv = clamp(base_suv - disp_pts / screen_sz, vec2<f32>(0.0), vec2<f32>(1.0));

    let blur_uv = (u.optics.y / max(screen_sz.x, screen_sz.y)) * select(0.0, 1.0, tier >= 2.0);

    // Subtle chromatic dispersion on Lens tier (tier >= 3.0)
    var backdrop_rgb: vec3<f32>;
    if (tier >= 3.0) {
        let disp_shift = n2 * (0.0028 * edge_factor);
        let r_ch = sample_blurred_field(clamp(refracted_suv + disp_shift, vec2<f32>(0.0), vec2<f32>(1.0)), t, blur_uv).r;
        let g_ch = sample_blurred_field(refracted_suv, t, blur_uv).g;
        let b_ch = sample_blurred_field(clamp(refracted_suv - disp_shift, vec2<f32>(0.0), vec2<f32>(1.0)), t, blur_uv).b;
        backdrop_rgb = vec3<f32>(r_ch, g_ch, b_ch);
    } else {
        backdrop_rgb = sample_blurred_field(refracted_suv, t, blur_uv);
    }

    // Internal vertical optical gradient (subtle glass thickness)
    let top_sheen = pow(1.0 - clamp(in.local_uv.y, 0.0, 1.0), 2.4) * u.optics.w * 0.42;

    // Directional bevel specular + Fresnel rim lighting
    let light_dir = normalize(u.lighting.xy);
    let rim_band = smoothstep(-3.0, -0.4, dist);
    let top_spec = max(dot(n2, light_dir), 0.0) * rim_band * u.optics.w * 1.45;
    let bot_bounce = max(dot(n2, -light_dir), 0.0) * rim_band * u.optics.z * 0.55;
    let fresnel_rim = rim_band * u.optics.z * 0.45;

    // Interactive touch-point local optical glow
    var touch_glow = 0.0;
    if (u.interaction.x >= 0.0 && u.interaction.y >= 0.0 && tier >= 2.0) {
        let dp = length(screen_pt - u.interaction.xy);
        let rad = select(46.0, 68.0, tier >= 3.0);
        touch_glow = exp(-(dp * dp) / (rad * rad)) * u.optics.w * 0.55;
    }

    // Composite glass tint + refracted optical field + specular lighting
    let tint_a = clamp(u.tint.a, 0.0, 1.0);
    var glass_rgb = mix(backdrop_rgb, u.tint.rgb, tint_a);
    glass_rgb += vec3<f32>(0.85, 0.92, 1.0) * (top_sheen + top_spec + touch_glow);
    glass_rgb += vec3<f32>(0.58, 0.77, 0.99) * (bot_bounce + fresnel_rim);

    // Output alpha: keeps underlying UI genuinely visible while preserving crisp text contrast
    let out_alpha = clamp((tint_a + 0.14 + fresnel_rim * 0.35) * mask * presence, 0.0, 0.92);

    // Premultiplied alpha output
    return vec4<f32>(glass_rgb * out_alpha, out_alpha);
}
