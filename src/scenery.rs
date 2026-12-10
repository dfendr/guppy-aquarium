//! Aquarium dressing: sine-displaced sand, rock pillars fish steer
//! around, kelp and boulders on the bed.

use bevy::{
    mesh::{PlaneMeshBuilder, TorusMeshBuilder},
    prelude::*,
};
use rand::Rng;

use crate::sim::{TANK_HALF, Obstacle};

const GROUND_FREQ: f32 = 0.008;
const GROUND_AMP: f32 = 12.0;
const GROUND_SUBDIVISIONS: u32 = 96;
const PILLAR_COUNT: usize = 6;
const KELP_COUNT: usize = 16;
const BOULDER_COUNT: usize = 10;
const RING_COUNT: usize = 4;
const WRECK_COUNT: usize = 4;
const CORAL_CLUMPS: usize = 6;
/// Sine bulge amplitude on pillar walls; avoidance adds this margin.
const PILLAR_BUMP: f32 = 0.18;

/// Two-term sine field; kelp and boulders sit on it.
pub fn ground_height(x: f32, z: f32) -> f32 {
    let f = GROUND_FREQ;
    ((x * f).sin() * (z * f).cos() * 0.6
        + (x * f * 2.7 + 1.3).sin() * (z * f * 2.3 - 0.7).cos() * 0.4)
        * GROUND_AMP
}

pub fn init(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    spawn_ground(commands, meshes, materials);
    spawn_pillars(commands, meshes, materials);
    spawn_rings(commands, meshes, materials);
    spawn_wrecks(commands, meshes, materials);
    spawn_coral(commands, meshes, materials);
    spawn_kelp(commands, meshes, materials);
    spawn_boulders(commands, meshes, materials);
}

/// Faint water volume: an unlit, barely-there tinted box. Unlit keeps
/// every face at one opacity, so no side reads as a light-angle sheet
/// the way a lit blend cuboid does.
pub fn water_volume(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.3, 0.62, 0.75, 0.05),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::default())),
        MeshMaterial3d(material),
        Transform {
            scale: TANK_HALF * 2.0,
            ..default()
        },
    ));
}

fn spawn_ground(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mut builder = PlaneMeshBuilder::from_size(Vec2::new(
        TANK_HALF.x * 2.0 + 600.0,
        TANK_HALF.z * 2.0 + 600.0,
    ));
    builder.subdivisions_x = GROUND_SUBDIVISIONS;
    builder.subdivisions_z = GROUND_SUBDIVISIONS;

    // Displace the XZ plane along Y with the sine field.
    let mut mesh = Mesh::from(builder);
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for vertex in positions.iter_mut() {
            vertex[1] = ground_height(vertex[0], vertex[2]);
        }
    }

    let material = materials.add(StandardMaterial {
        // Muted warm sand, dimmed by the deep water.
        base_color: Color::srgb(0.3, 0.28, 0.24),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material),
        Transform::from_translation(Vec3::new(0.0, -TANK_HALF.y, 0.0)),
    ));
}

/// Rocky cylinder: sine-bulged walls so pillars read as stone, not pipe.
fn rocky_cylinder(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    let mut mesh = Mesh::from(Cylinder::default());
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for vertex in positions.iter_mut() {
            // Bulge radially with height; unit cylinder radius is 0.5.
            // Taper the bulge to zero at the caps: a fast angular term
            // zigzags the rim, which folds the cap into a star fan.
            let taper = 1.0 - (vertex[1] * 2.0).abs().powi(4);
            let bump = 1.0 + PILLAR_BUMP * taper * (vertex[1] * 9.0).sin() * (vertex[0] * 7.0 + vertex[2] * 5.0).cos();
            vertex[0] *= bump;
            vertex[2] *= bump;
        }
    }
    meshes.add(mesh)
}

/// Full-height rock pillars; fish steer around them (see sim::flock).
fn spawn_pillars(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = rocky_cylinder(meshes);
    let material = materials.add(StandardMaterial {
        // Dark blue-slate stone: obstacles read against the fog.
        base_color: Color::srgb(0.12, 0.15, 0.19),
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..PILLAR_COUNT {
        let radius = rng.random_range(5.0..10.0);
        let x = rng.random_range(-TANK_HALF.x + 40.0..TANK_HALF.x - 40.0);
        let z = rng.random_range(-TANK_HALF.z + 30.0..TANK_HALF.z - 30.0);
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: Vec3::new(x, 0.0, z),
                scale: Vec3::new(radius * 2.0, TANK_HALF.y * 2.0, radius * 2.0),
                ..default()
            },
            // Bump margin so fish never scrape the bulges.
            Obstacle(radius * (1.0 + PILLAR_BUMP)),
        ));
    }
}

/// Standing stone rings fish swim through; dressing, no avoidance.
fn spawn_rings(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(TorusMeshBuilder::new(12.0, 16.0).build());
    let material = materials.add(StandardMaterial {
        // Weathered teal stone.
        base_color: Color::srgb(0.18, 0.22, 0.23),
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..RING_COUNT {
        let x = rng.random_range(-TANK_HALF.x + 60.0..TANK_HALF.x - 60.0);
        let z = rng.random_range(-TANK_HALF.z + 50.0..TANK_HALF.z - 50.0);
        let y = rng.random_range(-20.0..40.0);
        // Stand the ring up, then yaw and tilt it.
        let rotation =
            Quat::from_rotation_x(core::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(rng.random_range(0.0..core::f32::consts::TAU))
                * Quat::from_rotation_z(rng.random_range(-0.35..0.35));
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: Vec3::new(x, y, z),
                rotation,
                ..default()
            },
        ));
    }
}

/// Broken columns half-buried in the sand; dressing, no avoidance.
fn spawn_wrecks(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = rocky_cylinder(meshes);
    let material = materials.add(StandardMaterial {
        // Dark sunken timber and stone.
        base_color: Color::srgb(0.24, 0.22, 0.2),
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..WRECK_COUNT {
        let x = rng.random_range(-TANK_HALF.x..TANK_HALF.x) * 0.85;
        let z = rng.random_range(-TANK_HALF.z..TANK_HALF.z) * 0.85;
        let radius = rng.random_range(3.0..5.0);
        let height = rng.random_range(12.0..22.0);
        let y = -TANK_HALF.y + ground_height(x, z) + height * 0.3;
        // Tilt around a random horizontal axis; sunk third into the bed.
        let axis = Vec3::new(rng.random_range(-1.0..1.0), 0.0, rng.random_range(-1.0..1.0));
        let axis = if axis.length_squared() > 1e-6 {
            axis.normalize()
        } else {
            Vec3::X
        };
        let rotation = Quat::from_axis_angle(axis, rng.random_range(0.25..0.6));
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: Vec3::new(x, y, z),
                rotation,
                scale: Vec3::new(radius * 2.0, height, radius * 2.0),
                ..default()
            },
        ));
    }
}

/// Coral fans: small cone clusters on the bed; dressing, no avoidance.
fn spawn_coral(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(Cone::default());
    let materials_colors = [
        // Muted rose, amber, and mauve fans.
        Color::srgb(0.62, 0.32, 0.34),
        Color::srgb(0.68, 0.48, 0.3),
        Color::srgb(0.48, 0.3, 0.42),
    ];
    let coral_materials: Vec<Handle<StandardMaterial>> = materials_colors
        .into_iter()
        .map(|color| materials.add(StandardMaterial { base_color: color, ..default() }))
        .collect();

    let mut rng = rand::rng();
    for _ in 0..CORAL_CLUMPS {
        let cx = rng.random_range(-TANK_HALF.x..TANK_HALF.x) * 0.9;
        let cz = rng.random_range(-TANK_HALF.z..TANK_HALF.z) * 0.9;
        let base_y = -TANK_HALF.y + ground_height(cx, cz);
        let material = coral_materials[rng.random_range(0..coral_materials.len())].clone();
        for _ in 0..rng.random_range(3..6) {
            let x = cx + rng.random_range(-4.0..4.0);
            let z = cz + rng.random_range(-4.0..4.0);
            let height = rng.random_range(3.0..8.0);
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform {
                    translation: Vec3::new(x, base_y + height * 0.4, z),
                    scale: Vec3::new(height * 0.25, height, height * 0.25),
                    ..default()
                },
            ));
        }
    }
}

/// Thin kelp blades rooted on the sand; dressing only, no avoidance.
fn spawn_kelp(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(Cylinder::default());
    let material = materials.add(StandardMaterial {
        // Deep sea green.
        base_color: Color::srgb(0.1, 0.32, 0.24),
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..KELP_COUNT {
        let x = rng.random_range(-TANK_HALF.x..TANK_HALF.x) * 0.95;
        let z = rng.random_range(-TANK_HALF.z..TANK_HALF.z) * 0.95;
        let height = rng.random_range(10.0..22.0);
        let y = -TANK_HALF.y + ground_height(x, z) + height / 2.0;
        // Lean with the current instead of standing bolt upright.
        let lean = Vec3::new(rng.random_range(-0.18..0.18), 0.0, rng.random_range(-0.18..0.18));
        let rotation = Quat::from_axis_angle(lean.normalize_or_zero(), lean.length());
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: Vec3::new(x, y, z),
                rotation,
                scale: Vec3::new(1.2, height, 1.2),
                ..default()
            },
        ));
    }
}

/// Squashed boulders scattered on the bed; dressing only.
fn spawn_boulders(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(Sphere::default());
    let material = materials.add(StandardMaterial {
        // Blue-grey bedrock.
        base_color: Color::srgb(0.22, 0.25, 0.28),
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..BOULDER_COUNT {
        let x = rng.random_range(-TANK_HALF.x..TANK_HALF.x) * 0.9;
        let z = rng.random_range(-TANK_HALF.z..TANK_HALF.z) * 0.9;
        let scale = rng.random_range(2.0..6.0);
        let y = -TANK_HALF.y + ground_height(x, z) + scale * 0.2;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: Vec3::new(x, y, z),
                // Squash into a dome half-buried in the sand.
                scale: Vec3::new(scale, scale * 0.6, scale),
                ..default()
            },
        ));
    }
}