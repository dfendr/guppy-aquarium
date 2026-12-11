//! Obra Dinn style look: posterize luminance with a Bayer ordered dither,
//! then map through a two color ramp.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;

struct DitherSettings {
    enabled: f32,
    levels: f32,
    dither_amount: f32,
    screen_size: vec2<f32>,
    ramp_low: vec4<f32>,
    ramp_high: vec4<f32>,
}
@group(0) @binding(2) var<uniform> settings: DitherSettings;

// Classic 4x4 Bayer matrix, values 0..15.
const BAYER: array<vec4<f32>, 4> = array<vec4<f32>, 4>(
    vec4<f32>(0.0, 8.0, 2.0, 10.0),
    vec4<f32>(12.0, 4.0, 14.0, 6.0),
    vec4<f32>(3.0, 11.0, 1.0, 9.0),
    vec4<f32>(15.0, 7.0, 13.0, 5.0),
);

// Grade applied in every mode: a touch more colour, a soft vignette.
const SATURATION: f32 = 1.12;
const VIGNETTE: f32 = 0.45;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let src = textureSample(screen_texture, texture_sampler, in.uv);

    // Saturation around luminance, then a centred vignette.
    let lum0 = dot(src.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let sat = src.rgb + (src.rgb - vec3<f32>(lum0)) * (SATURATION - 1.0);
    let off = in.uv - vec2<f32>(0.5);
    let vig = 1.0 - VIGNETTE * dot(off, off) * 2.0;
    let graded = sat * vig;

    if settings.enabled < 0.5 {
        return vec4<f32>(graded, src.a);
    }

    let px = vec2<u32>(in.uv * settings.screen_size);
    let dither = BAYER[px.y & 3u][px.x & 3u] / 16.0 - 0.5;

    let lum = dot(sat, vec3<f32>(0.299, 0.587, 0.114));
    let stepped = floor(lum * settings.levels + dither * settings.dither_amount + 0.5);
    let t = clamp(stepped / (settings.levels - 1.0), 0.0, 1.0);

    let color = mix(settings.ramp_low.rgb, settings.ramp_high.rgb, t);
    return vec4<f32>(color * vig, 1.0);
}