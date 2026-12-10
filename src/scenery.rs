//! Aquarium dressing: sine-displaced sand, rock pillars fish steer
//! around, kelp and boulders on the bed.

use bevy::{mesh::PlaneMeshBuilder, prelude::*};
use rand::Rng;

use crate::sim::{TANK_HALF, Obstacle};

const GROUND_FREQ: f32 = 0.008;
const GROUND_AMP: f32 = 12.0;
const GROUND_SUBDIVISIONS: u32 = 96;
const PILLAR_COUNT: usize = 6;
const KELP_COUNT: usize = 24;
const BOULDER_COUNT: usize = 14;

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
    spawn_kelp(commands, meshes, materials);
    spawn_boulders(commands, meshes, materials);
}

fn spawn_ground(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mut builder = PlaneMeshBuilder::from_size(Vec2::new(
        TANK_HALF.x * 2.0 + 160.0,
        TANK_HALF.z * 2.0 + 160.0,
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
        base_color: Color::srgb(0.76, 0.68, 0.5),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material),
        Transform::from_translation(Vec3::new(0.0, -TANK_HALF.y, 0.0)),
    ));
}

/// Full-height rock pillars; fish steer around them (see sim::flock).
fn spawn_pillars(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(Cylinder::default());
    let material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.28, 0.24, 0.2),
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..PILLAR_COUNT {
        let radius = rng.random_range(8.0..16.0);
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
            Obstacle(radius),
        ));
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
        base_color: Color::srgb(0.15, 0.4, 0.16),
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..KELP_COUNT {
        let x = rng.random_range(-TANK_HALF.x..TANK_HALF.x) * 0.95;
        let z = rng.random_range(-TANK_HALF.z..TANK_HALF.z) * 0.95;
        let height = rng.random_range(14.0..34.0);
        let y = -TANK_HALF.y + ground_height(x, z) + height / 2.0;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: Vec3::new(x, y, z),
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
        base_color: Color::srgb(0.35, 0.32, 0.28),
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..BOULDER_COUNT {
        let x = rng.random_range(-TANK_HALF.x..TANK_HALF.x) * 0.9;
        let z = rng.random_range(-TANK_HALF.z..TANK_HALF.z) * 0.9;
        let scale = rng.random_range(3.0..9.0);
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