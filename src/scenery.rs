//! Aquarium dressing: kelp groves, wrecks, coral and boulders
//! planted on the marching-cubes bed, spread out by min-gap sampling.

use bevy::{
    mesh::TorusMeshBuilder,
    prelude::*,
};
use rand::Rng;

use crate::sim::{TANK_HALF, Obstacle};
use crate::terrain::Terrain;

const KELP_COUNT: usize = 16;
const BOULDER_COUNT: usize = 10;
const WRECK_COUNT: usize = 4;
const CORAL_CLUMPS: usize = 6;
/// Sine bulge amplitude on the wreck columns' walls.
const PILLAR_BUMP: f32 = 0.18;
/// Min gap between wrecks and the groves already placed.
const WRECK_GAP: f32 = 50.0;
/// Min gap between boulder clumps.
const BOULDER_GAP: f32 = 26.0;
/// Min gap between coral clumps.
const CORAL_GAP: f32 = 30.0;
/// Anemone colonies on the bed.
const ANEMONE_CLUMPS: usize = 6;
/// Stone ring hole and outer radii.
const RING_INNER: f32 = 12.0;
const RING_OUTER: f32 = 16.0;
/// Min gap between anemone colonies.
const ANEMONE_GAP: f32 = 24.0;
/// Min gap between single kelp blades.
const BLADE_GAP: f32 = 12.0;

/// Tags everything plant-bed planting spawns, so Refresh can
/// despawn and replant the whole dressing in one pass.
#[derive(Component)]
pub struct Planted;

pub fn init(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
) {
    plant_bed(commands, meshes, materials, terrain);
}

/// Plant groves, wrecks, coral, blades and boulders with one shared
/// rng and gap list, so big objects never land on each other.
/// Pub: the menu's Refresh scene calls it after rerolling the bed.
pub fn plant_bed(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
) {
    let mut rng = rand::rng();
    let mut taken: Vec<Vec2> = Vec::new();
    spawn_kelp_towers(commands, meshes, materials, terrain, &mut rng, &mut taken);
    spawn_rings(commands, meshes, materials, &mut rng);
    spawn_wrecks(commands, meshes, materials, terrain, &mut rng, &mut taken);
    spawn_coral(commands, meshes, materials, terrain, &mut rng, &mut taken);
    spawn_anemones(commands, meshes, materials, terrain, &mut rng, &mut taken);
    spawn_kelp(commands, meshes, materials, terrain, &mut rng, &mut taken);
    spawn_boulders(commands, meshes, materials, terrain, &mut rng, &mut taken);
}

/// Jittered cell centres in 0..1, one per grid cell: a guaranteed
/// spread for the big objects, which rejection sampling can miss.
fn grid_spots(cols: u32, rows: u32, rng: &mut impl Rng) -> Vec<Vec2> {
    let mut spots = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let jitter = 0.35;
            spots.push(Vec2::new(
                (c as f32 + 0.5 + rng.random_range(-jitter..jitter)) / cols as f32,
                (r as f32 + 0.5 + rng.random_range(-jitter..jitter)) / rows as f32,
            ));
        }
    }
    spots
}

/// Rejection-sample a spread-out spot; falls back after 60 tries.
fn scatter_spot(
    rng: &mut impl Rng,
    x: std::ops::Range<f32>,
    z: std::ops::Range<f32>,
    min_gap: f32,
    taken: &mut Vec<Vec2>,
) -> Vec2 {
    for _ in 0..60 {
        let p = Vec2::new(rng.random_range(x.clone()), rng.random_range(z.clone()));
        if taken.iter().all(|q| (p - *q).length() >= min_gap) {
            taken.push(p);
            return p;
        }
    }
    let p = Vec2::new(rng.random_range(x.clone()), rng.random_range(z.clone()));
    taken.push(p);
    p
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

/// Rocky cylinder: sine-bulged walls so pillars read as stone, not pipe.
pub(crate) fn rocky_cylinder(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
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

/// Sway tuning per stalk; see sway_kelp.
#[derive(Component)]
pub struct Sway {
    /// Horizontal axis the stalk leans around.
    pub(crate) axis: Vec3,
    /// Static lean so columns never stand bolt upright.
    pub(crate) lean: Quat,
    pub(crate) phase: f32,
    /// Lean amplitude in radians; water sway is small.
    pub(crate) amp: f32,
    /// Sway speed in radians per second.
    pub(crate) speed: f32,
}

/// Tapered kelp stalk with its base at y=0, so sway pivots at the
/// holdfast instead of the stalk centre.
pub(crate) fn kelp_stalk(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    let mut mesh = Mesh::from(Cylinder::default());
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for vertex in positions.iter_mut() {
            // Unit cylinder spans y in [-0.5, 0.5]; root it at 0.
            let y = vertex[1] + 0.5;
            vertex[1] = y;
            // Holdfast flare, then taper to a thin tip.
            let flare = 1.0 + 0.5 * (1.0 - y).powi(3);
            let taper = 1.0 - 0.8 * y;
            let scale = flare * taper;
            vertex[0] *= scale;
            vertex[2] *= scale;
        }
    }
    meshes.add(mesh)
}

/// Giant kelp columns in place of the old rock pillars: fish still
/// steer around each grove, and the stalks waver with the current.
fn spawn_kelp_towers(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    rng: &mut impl Rng,
    taken: &mut Vec<Vec2>,
) {
    let mesh = kelp_stalk(meshes);
    let material = materials.add(StandardMaterial {
        // Olive-green stalks, legible against the fog.
        base_color: Color::srgb(0.2, 0.3, 0.19),
        ..default()
    });

    for spot in grid_spots(3, 2, rng) {
        let x = -TANK_HALF.x + 40.0 + spot.x * (TANK_HALF.x - 40.0) * 2.0;
        let z = -TANK_HALF.z + 30.0 + spot.y * (TANK_HALF.z - 30.0) * 2.0;
        taken.push(Vec2::new(x, z));
        let base_y = terrain.surface(x, z) - 3.0;
        let top = TANK_HALF.y - 5.0;
        let spread = rng.random_range(5.0..9.0);
        for _ in 0..rng.random_range(6..10) {
            let ox = x + rng.random_range(-spread..spread);
            let oz = z + rng.random_range(-spread..spread);
            let height = (top - base_y) * rng.random_range(0.85..1.0);
            let radius = rng.random_range(2.5..4.5);
            let lean_axis = Vec3::new(rng.random_range(-1.0..1.0), 0.0, rng.random_range(-1.0..1.0));
            let lean_axis = if lean_axis.length_squared() > 1e-6 {
                lean_axis.normalize()
            } else {
                Vec3::X
            };
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform {
                    translation: Vec3::new(ox, base_y, oz),
                    scale: Vec3::new(radius, height, radius),
                    ..default()
                },
                Planted,
                Sway {
                    axis: lean_axis,
                    lean: Quat::from_axis_angle(
                        lean_axis,
                        rng.random_range(0.05..0.16) * if rng.random_bool(0.5) { 1.0 } else { -1.0 },
                    ),
                    phase: rng.random_range(0.0..core::f32::consts::TAU),
                    amp: rng.random_range(0.03..0.07),
                    speed: rng.random_range(0.5..1.1),
                },
            ));
        }
        // Grove marker: fish steer around the cluster, not each stalk.
        commands.spawn((
            Obstacle(spread + 4.0),
            Transform::from_translation(Vec3::new(x, 0.0, z)),
            Planted,
        ));
    }
}

/// Gentle underwater waver: each stalk leans on its own slow sine.
pub fn sway_kelp(time: Res<Time>, mut q: Query<(&Sway, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (sway, mut transform) in &mut q {
        let wave = (t * sway.speed + sway.phase).sin();
        transform.rotation = sway.lean * Quat::from_axis_angle(sway.axis, sway.amp * wave);
    }
}

/// Standing stone rings; life steers around them like the groves.
/// Placed on a jittered 2x2 grid so they spread like the groves.
fn spawn_rings(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    rng: &mut impl Rng,
) {
    let mesh = meshes.add(TorusMeshBuilder::new(RING_INNER, RING_OUTER).build());
    let material = materials.add(StandardMaterial {
        // Weathered teal stone.
        base_color: Color::srgb(0.18, 0.22, 0.23),
        ..default()
    });

    for spot in grid_spots(2, 2, rng) {
        let x = -TANK_HALF.x + 60.0 + spot.x * (TANK_HALF.x - 60.0) * 2.0;
        let z = -TANK_HALF.z + 50.0 + spot.y * (TANK_HALF.z - 50.0) * 2.0;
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
            // Life steers around the whole ring, not its wall.
            Obstacle(RING_OUTER),
            Planted,
        ));
    }
}

/// Broken columns half-buried in the sand; dressing, no avoidance.
fn spawn_wrecks(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    rng: &mut impl Rng,
    taken: &mut Vec<Vec2>,
) {
    let mesh = rocky_cylinder(meshes);
    let material = materials.add(StandardMaterial {
        // Dark sunken timber and stone.
        base_color: Color::srgb(0.24, 0.22, 0.2),
        ..default()
    });

    for _ in 0..WRECK_COUNT {
        // Scatter, not a grid: wrecks must dodge the groves in taken.
        let spot = scatter_spot(
            rng,
            -TANK_HALF.x * 0.85..TANK_HALF.x * 0.85,
            -TANK_HALF.z * 0.85..TANK_HALF.z * 0.85,
            WRECK_GAP,
            taken,
        );
        let (x, z) = (spot.x, spot.y);
        let radius = rng.random_range(3.0..5.0);
        let height = rng.random_range(12.0..22.0);
        let y = terrain.surface(x, z) + height * 0.3;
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
            // Life steers around the wreck column.
            Obstacle(radius + 2.0),
            Planted,
        ));
    }
}

/// Coral colonies grown from L-system rewriting rules; dressing.
fn spawn_coral(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    rng: &mut impl Rng,
    taken: &mut Vec<Vec2>,
) {
    let materials_colors = [
        // Muted rose, amber, and mauve fans.
        Color::srgb(0.62, 0.32, 0.34),
        Color::srgb(0.68, 0.48, 0.3),
        Color::srgb(0.48, 0.3, 0.42),
    ];
    let coral_materials: Vec<Handle<StandardMaterial>> = materials_colors
        .into_iter()
        .map(|color| {
            materials.add(StandardMaterial {
                base_color: color,
                double_sided: true,
                ..default()
            })
        })
        .collect();

    for _ in 0..CORAL_CLUMPS {
        let spot = scatter_spot(
            rng,
            -TANK_HALF.x * 0.9..TANK_HALF.x * 0.9,
            -TANK_HALF.z * 0.9..TANK_HALF.z * 0.9,
            CORAL_GAP,
            taken,
        );
        let (cx, cz) = (spot.x, spot.y);
        let base_y = terrain.surface(cx, cz);
        let material = coral_materials[rng.random_range(0..coral_materials.len())].clone();
        let mesh = crate::flora::coral_mesh(meshes, rng);
        let scale = rng.random_range(3.5..7.0);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform {
                translation: Vec3::new(cx, base_y - 0.5, cz),
                rotation: Quat::from_rotation_y(rng.random_range(0.0..core::f32::consts::TAU)),
                scale: Vec3::splat(scale),
                ..default()
            },
            Planted,
        ));
    }
}

/// Anemone colonies: glowing tentacle rings on the bed; dressing.
fn spawn_anemones(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    rng: &mut impl Rng,
    taken: &mut Vec<Vec2>,
) {
    let mesh = crate::flora::anemone_mesh(meshes);
    // Bioluminescent teal and rose colonies.
    let palette = [
        (Color::srgb(0.15, 0.45, 0.42), Color::srgb(0.05, 0.16, 0.15)),
        (Color::srgb(0.5, 0.25, 0.35), Color::srgb(0.18, 0.09, 0.12)),
    ];
    let materials: Vec<Handle<StandardMaterial>> = palette
        .into_iter()
        .map(|(color, emissive)| {
            materials.add(StandardMaterial {
                base_color: color,
                emissive: emissive.into(),
                double_sided: true,
                ..default()
            })
        })
        .collect();

    for _ in 0..ANEMONE_CLUMPS {
        let spot = scatter_spot(
            rng,
            -TANK_HALF.x * 0.9..TANK_HALF.x * 0.9,
            -TANK_HALF.z * 0.9..TANK_HALF.z * 0.9,
            ANEMONE_GAP,
            taken,
        );
        let (x, z) = (spot.x, spot.y);
        let base_y = terrain.surface(x, z);
        let material = materials[rng.random_range(0..materials.len())].clone();
        let scale = rng.random_range(2.0..4.5);
        let lean_axis = Vec3::new(rng.random_range(-1.0..1.0), 0.0, rng.random_range(-1.0..1.0));
        let lean_axis = lean_axis.normalize_or(Vec3::X);
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            Transform {
                translation: Vec3::new(x, base_y - 0.3, z),
                scale: Vec3::splat(scale),
                ..default()
            },
            Planted,
            Sway {
                axis: lean_axis,
                lean: Quat::IDENTITY,
                phase: rng.random_range(0.0..core::f32::consts::TAU),
                amp: 0.05,
                speed: rng.random_range(0.4..0.9),
            },
        ));
    }
}

/// Thin kelp blades rooted on the sand; dressing only, no avoidance.
fn spawn_kelp(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    rng: &mut impl Rng,
    taken: &mut Vec<Vec2>,
) {
    let mesh = meshes.add(Cylinder::default());
    let material = materials.add(StandardMaterial {
        // Deep sea green.
        base_color: Color::srgb(0.1, 0.32, 0.24),
        ..default()
    });

    for _ in 0..KELP_COUNT {
        let spot = scatter_spot(
            rng,
            -TANK_HALF.x * 0.95..TANK_HALF.x * 0.95,
            -TANK_HALF.z * 0.95..TANK_HALF.z * 0.95,
            BLADE_GAP,
            taken,
        );
        let (x, z) = (spot.x, spot.y);
        let height = rng.random_range(10.0..22.0);
        let y = terrain.surface(x, z) + height / 2.0;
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
            Planted,
        ));
    }
}

/// Squashed boulders scattered on the bed; dressing only.
fn spawn_boulders(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    rng: &mut impl Rng,
    taken: &mut Vec<Vec2>,
) {
    let mesh = meshes.add(Sphere::default());
    let material = materials.add(StandardMaterial {
        // Blue-grey bedrock.
        base_color: Color::srgb(0.22, 0.25, 0.28),
        ..default()
    });

    for _ in 0..BOULDER_COUNT {
        let spot = scatter_spot(
            rng,
            -TANK_HALF.x * 0.9..TANK_HALF.x * 0.9,
            -TANK_HALF.z * 0.9..TANK_HALF.z * 0.9,
            BOULDER_GAP,
            taken,
        );
        let (x, z) = (spot.x, spot.y);
        let scale = rng.random_range(2.0..6.0);
        let y = terrain.surface(x, z) + scale * 0.2;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: Vec3::new(x, y, z),
                // Squash into a dome half-buried in the sand.
                scale: Vec3::new(scale, scale * 0.6, scale),
                ..default()
            },
            Planted,
        ));
    }
}