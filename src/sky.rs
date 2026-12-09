//! Textured sky: a procedural gradient + wind-streak image mapped to an
//! inside-out sphere parented to the camera, so it never clips or shifts.

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};

const TEX_W: u32 = 512;
const TEX_H: u32 = 256;
const SKY_RADIUS: f32 = 880.0;

const ZENITH: [f32; 3] = [0.34, 0.45, 0.60];
const HORIZON: [f32; 3] = [0.80, 0.79, 0.71];
const NADIR: [f32; 3] = [0.26, 0.30, 0.36];

/// Spawns the sky as a child of the camera. Call right after the camera
/// spawn so the ChildOf target exists in the same command batch.
pub fn spawn_sky(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    camera: Entity,
) {
    let texture = images.add(Image::new(
        Extent3d {
            width: TEX_W,
            height: TEX_H,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        sky_pixels(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    let material = materials.add(StandardMaterial {
        unlit: true,
        base_color_texture: Some(texture),
        // See the sphere from the inside.
        cull_mode: Some(Face::Front),
        ..default()
    });

    commands.spawn((
        Mesh3d(meshes.add(Sphere::default())),
        MeshMaterial3d(material),
        ChildOf(camera),
        // Primitive sphere radius is 0.5.
        Transform::from_scale(Vec3::splat(SKY_RADIUS * 2.0)),
    ));
}

fn sky_pixels() -> Vec<u8> {
    let mut pixels = vec![0u8; (TEX_W * TEX_H * 4) as usize];

    for y in 0..TEX_H {
        let v = y as f32 / (TEX_H - 1) as f32;
        // Latitude gradient: zenith at the top edge, nadir at the bottom.
        let base = if v < 0.5 {
            mix(ZENITH, HORIZON, v * 2.0)
        } else {
            mix(HORIZON, NADIR, (v - 0.5) * 2.0)
        };

        for x in 0..TEX_W {
            let px = (x + y * TEX_W) as usize * 4;
            write_pixel(&mut pixels, px, base);
        }
    }

    pixels
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn write_pixel(pixels: &mut [u8], offset: usize, base: [f32; 3]) {
    for c in 0..3 {
        pixels[offset + c] = (base[c].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    pixels[offset + 3] = 255;
}