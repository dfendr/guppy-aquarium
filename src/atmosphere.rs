//! Atmosphere: god-ray shafts and a rippling light ceiling. The rays
//! are additive cones falling from the surface; the ceiling is a wave
//! grid seen from below, one layer spinning slowly so the relief
//! shimmers.

use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use rand::Rng;

use crate::sim::TANK_HALF;

/// Light shafts falling from the surface.
const RAY_COUNT: usize = 6;
/// Ray base radius in world units.
const RAY_RADIUS: f32 = 18.0;
/// Ray length: surface to mid water, above the bed crests.
const RAY_LENGTH: f32 = 65.0;
/// Shader path for the soft-edged shaft material.
const GODRAY_SHADER: &str = "shaders/godray.wesl";
/// Shaft tint alpha at the cone core.
const RAY_ALPHA: f32 = 0.03;
/// Sharpness of the silhouette fade.
const RAY_RIM_POW: f32 = 2.0;
/// Depth over which the cone base dissolves.
const RAY_FADE: f32 = 25.0;
/// Ceiling wave grid resolution per side.
const CEILING_RES: u32 = 40;
/// Ceiling wave amplitudes and frequencies (x freq, z freq, amp).
const WAVE_A: (f32, f32, f32) = (0.05, 0.07, 2.2);
const WAVE_B: (f32, f32, f32) = (0.11, 0.09, 1.1);

/// Per-ray sway tuning; see sway_rays.
#[derive(Component)]
pub(crate) struct RaySway {
    axis: Vec3,
    tilt: f32,
    amp: f32,
    speed: f32,
    phase: f32,
}

/// Ceiling layers spin slowly in opposition.
#[derive(Component)]
pub(crate) struct CeilingSpin {
    speed: f32,
}

pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ray_materials: ResMut<Assets<GodrayMaterial>>,
) {
    spawn_rays(&mut commands, &mut meshes, &mut ray_materials);
    spawn_ceiling(&mut commands, &mut meshes, &mut materials);
}

/// Soft-edged light shafts: rim and length fades replace the cone silhouette.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct GodrayMaterial {
    #[uniform(0)]
    tint: LinearRgba,
    #[uniform(1)]
    rim_pow: f32,
    #[uniform(2)]
    bottom_y: f32,
    #[uniform(3)]
    soft_len: f32,
}

impl Material for GodrayMaterial {
    fn fragment_shader() -> ShaderRef {
        GODRAY_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
}

/// Additive cones: rim fade softens the silhouette so shafts read as light.
fn spawn_rays(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<GodrayMaterial>,
) {
    let mesh = meshes.add(Cone::default());
    let surface_y = TANK_HALF.y - 2.0;
    let material = materials.add(GodrayMaterial {
        tint: Color::srgb(0.4, 0.75, 0.85).to_linear().with_alpha(RAY_ALPHA),
        rim_pow: RAY_RIM_POW,
        bottom_y: surface_y - RAY_LENGTH,
        soft_len: RAY_FADE,
    });

    let mut rng = rand::rng();
    for _ in 0..RAY_COUNT {
        let x = rng.random_range(-TANK_HALF.x * 0.85..TANK_HALF.x * 0.85);
        let z = rng.random_range(-TANK_HALF.z * 0.85..TANK_HALF.z * 0.85);
        let axis = Vec3::new(rng.random_range(-1.0..1.0), 0.0, rng.random_range(-1.0..1.0));
        let axis = axis.normalize_or(Vec3::X);
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            // Cone apex sits at +Y half-height; park the apex at the surface.
            Transform::from_translation(Vec3::new(x, surface_y - RAY_LENGTH * 0.5, z))
                .with_scale(Vec3::new(RAY_RADIUS * 2.0, RAY_LENGTH, RAY_RADIUS * 2.0)),
            RaySway {
                axis,
                tilt: rng.random_range(0.02..0.06),
                amp: rng.random_range(0.02..0.05),
                speed: rng.random_range(0.08..0.2),
                phase: rng.random_range(0.0..core::f32::consts::TAU),
            },
        ));
    }
}

/// Gentle tilt waver on each shaft, pivoted at the surface.
pub fn sway_rays(time: Res<Time>, mut q: Query<(&RaySway, &mut Transform)>) {
    let t = time.elapsed_secs();
    // Cone apex in local units; scale.y stretches it to RAY_LENGTH.
    let apex = Vec3::Y * (RAY_LENGTH * 0.5);
    for (sway, mut transform) in &mut q {
        let wave = (t * sway.speed + sway.phase).sin();
        let angle = sway.tilt + sway.amp * wave;
        let rot = Quat::from_axis_angle(sway.axis, angle);
        // Shift translation so the apex stays at the surface.
        let old_apex = transform.rotation * apex;
        transform.translation += old_apex - rot * apex;
        transform.rotation = rot;
    }
}

/// One wave-grid plane under the surface line, spinning slowly.
fn spawn_ceiling(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = wave_grid(meshes);
    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.5, 0.85, 0.95, 0.09),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        ..default()
    });

    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform {
            translation: Vec3::new(0.0, TANK_HALF.y - 2.0, 0.0),
            scale: Vec3::splat(1.15),
            ..default()
        },
        CeilingSpin { speed: 0.016 },
    ));
}

/// Slow opposed spin so the two wave patterns interfere and shimmer.
pub fn spin_ceiling(time: Res<Time>, mut q: Query<(&CeilingSpin, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (spin, mut transform) in &mut q {
        transform.rotation = Quat::from_rotation_y(t * spin.speed);
    }
}

/// Static wave relief grid covering the tank footprint.
fn wave_grid(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    let n = CEILING_RES;
    let span = TANK_HALF.xz() * 2.4;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(((n + 1) * (n + 1)) as usize);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(positions.len());
    let mut indices: Vec<u32> = Vec::new();

    for rz in 0..=n {
        for rx in 0..=n {
            let x = (rx as f32 / n as f32 - 0.5) * span.x;
            let z = (rz as f32 / n as f32 - 0.5) * span.y;
            // Sum of two sine ridges; the product form keeps it smooth.
            let y = (x * WAVE_A.0).sin() * (z * WAVE_A.1).cos() * WAVE_A.2
                + (x * WAVE_B.0).cos() * (z * WAVE_B.1).sin() * WAVE_B.2;
            positions.push([x, y, z]);
            normals.push([0.0, 1.0, 0.0]);
        }
    }
    for rz in 0..n {
        for rx in 0..n {
            let a = rz * (n + 1) + rx;
            let b = a + 1;
            let c = a + n + 1;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    meshes.add(
        bevy::mesh::Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        )
        .with_inserted_indices(bevy::mesh::Indices::U32(indices))
        .with_inserted_attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(bevy::mesh::Mesh::ATTRIBUTE_NORMAL, normals),
    )
}