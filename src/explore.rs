//! Exploration mode: first-person swimming through an endless ocean.
//! Chunks stream in around the swimmer, each seeded with a biome —
//! reef, kelp, fishery, sand or deep. The world generates as you go.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    input::mouse::MouseMotion,
    mesh::{Indices, Mesh, PrimitiveTopology, TorusMeshBuilder},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use rand::{Rng, SeedableRng, rngs::StdRng};

use crate::atmosphere::GodrayMaterial;
use crate::{atmosphere, bubbles, fauna, motes, plankton};
use crate::scenery;
use crate::sim::{self, BirdAssets, Velocity};
use crate::terrain;

/// Side length of one terrain chunk, world units.
const CHUNK: f32 = 256.0;
/// Grid cells per chunk side for the bed mesh.
const CHUNK_RES: usize = 24;
/// Chunks kept loaded around the swimmer (Chebyshev).
const VIEW_RADIUS: i32 = 2;
/// Water surface height in the open ocean.
const WATER_SURFACE: f32 = 55.0;
/// Swim spawn height above the bed.
const SPAWN_HEIGHT: f32 = 25.0;
/// Camera clearance above the bed.
const BED_MARGIN: f32 = 4.0;
/// Camera clearance below the surface.
const SURFACE_MARGIN: f32 = 3.0;
/// Swim speed in world units per second.
const SWIM_SPEED: f32 = 34.0;
/// Movement smoothing rate per second.
const SWIM_SMOOTH: f32 = 6.0;
/// Mouse look sensitivity.
const LOOK_SENS: f32 = 0.0022;
/// Pitch clamp in radians.
const PITCH_LIMIT: f32 = 1.5;

/// Base noise frequency for bed shapes.
const BED_FREQ: f32 = 0.008;
/// Ridge detail frequency and amplitude.
const RIDGE_FREQ: f32 = 0.025;
const RIDGE_AMP: f32 = 3.0;
/// Fixed seeds keeping bed and ridge noise distinct.
const RIDGE_SEED: u32 = 0x5eed;
const MOTTLE_SEED: u32 = 0xc0ffee;
/// Hash mixing constants for chunk seeds.
const MIX_A: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_B: u64 = 0xC2B2_AE3D_27D4_EB4F;
const MIX_C: u64 = 0x1656_67B1_9E37_79F9;
/// Fixed salt mixing chunk seed into flora placement rng.
const FLORA_SALT: u64 = 0x1234_5678;

/// Fish scale in the open ocean.
const EXPLORE_FISH_SCALE: f32 = 3.2;
/// School containment radius factor of a chunk.
const SCHOOL_RADIUS: f32 = 0.55;
/// Fish speed band, world units per second.
const FISH_MIN_SPEED: f32 = 6.0;
const FISH_MAX_SPEED: f32 = 20.0;
/// Boid tuning for school swimming.
const FISH_PERCEPTION: f32 = 26.0;
const FISH_SEPARATION: f32 = 8.0;
const SEP_FORCE: f32 = 40.0;
const ALIGN_FORCE: f32 = 25.0;
const ANCHOR_PULL: f32 = 30.0;
const WANDER_FORCE: f32 = 12.0;
const BED_FORCE: f32 = 60.0;
/// Fish hold this far above the bed.
const FISH_BED_MARGIN: f32 = 6.0;

/// One ocean scene type; chunks are seeded with one each.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Biome {
    Reef,
    Kelp,
    Fishery,
    Sand,
    Deep,
}

/// Per-biome shape, palette, fog and population rules.
struct Look {
    bias: f32,
    amp: f32,
    deep: [f32; 3],
    crest: [f32; 3],
    fog: Color,
    fog_start: f32,
    fog_end: f32,
    ambient: f32,
    fish: usize,
}

impl Biome {
    fn salt(self) -> u32 {
        match self {
            Biome::Reef => 0x0f1e,
            Biome::Kelp => 0x23d5,
            Biome::Fishery => 0x47ec,
            Biome::Sand => 0x5bdf,
            Biome::Deep => 0x71a2,
        }
    }

    fn look(self) -> Look {
        match self {
            Biome::Reef => Look {
                bias: -28.0,
                amp: 16.0,
                deep: [0.1, 0.12, 0.14],
                crest: [0.5, 0.42, 0.3],
                fog: Color::srgb(0.01, 0.1, 0.17),
                fog_start: 130.0,
                fog_end: 500.0,
                ambient: 0.7,
                fish: 46,
            },
            Biome::Kelp => Look {
                bias: -42.0,
                amp: 9.0,
                deep: [0.08, 0.12, 0.1],
                crest: [0.38, 0.36, 0.24],
                fog: Color::srgb(0.02, 0.1, 0.1),
                fog_start: 110.0,
                fog_end: 480.0,
                ambient: 0.6,
                fish: 32,
            },
            Biome::Fishery => Look {
                bias: -34.0,
                amp: 5.0,
                deep: [0.1, 0.1, 0.11],
                crest: [0.42, 0.38, 0.3],
                fog: Color::srgb(0.05, 0.1, 0.1),
                fog_start: 90.0,
                fog_end: 420.0,
                ambient: 0.55,
                fish: 50,
            },
            Biome::Sand => Look {
                bias: -52.0,
                amp: 7.0,
                deep: [0.12, 0.14, 0.16],
                crest: [0.55, 0.48, 0.34],
                fog: Color::srgb(0.01, 0.09, 0.16),
                fog_start: 130.0,
                fog_end: 500.0,
                ambient: 0.7,
                fish: 22,
            },
            Biome::Deep => Look {
                bias: -95.0,
                amp: 22.0,
                deep: [0.04, 0.06, 0.1],
                crest: [0.16, 0.2, 0.28],
                fog: Color::srgb(0.004, 0.02, 0.05),
                fog_start: 40.0,
                fog_end: 300.0,
                ambient: 0.35,
                fish: 14,
            },
        }
    }
}

/// Which world the game is showing; the menu flips it.
#[derive(Resource)]
pub struct WorldMode {
    pub explore: bool,
    /// Set when a switch or reseed awaits a rebuild.
    pub dirty: bool,
    /// World seed; "New world" rerolls it.
    pub seed: u64,
}

impl WorldMode {
    /// Startup state; --explore launches straight into the ocean.
    /// Dirty always: the first frame builds the target world.
    pub fn startup() -> Self {
        let explore = std::env::args().any(|a| a == "--explore");
        Self {
            explore,
            dirty: true,
            seed: rand::rng().random(),
        }
    }
}

/// True while the aquarium is the active mode.
pub fn in_aquarium(mode: Res<WorldMode>) -> bool {
    !mode.explore
}

/// True while exploration is the active mode.
pub fn in_explore(mode: Res<WorldMode>) -> bool {
    mode.explore
}

/// True while a mode switch awaits the rebuild.
pub fn needs_rebuild(mode: Res<WorldMode>) -> bool {
    mode.dirty
}

/// Menu visibility, so the cursor grab can follow it.
#[derive(Resource, Default)]
pub struct UiState {
    pub menu_open: bool,
}

/// First-person look and swim momentum.
#[derive(Resource)]
pub struct SwimLook {
    pub yaw: f32,
    pub pitch: f32,
    pub velocity: Vec3,
}

impl Default for SwimLook {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: -0.1,
            velocity: Vec3::ZERO,
        }
    }
}

/// Tags every entity belonging to one chunk.
#[derive(Component)]
pub struct ChunkBound(pub IVec2);

/// School anchor: fish hold near it inside their chunk.
#[derive(Component)]
pub struct Swimmer {
    anchor: Vec3,
    radius: f32,
    phase: f32,
}

/// Mesh and material assets one chunk owns; freed on unload.
#[derive(Default)]
struct ChunkRecord {
    meshes: Vec<Handle<Mesh>>,
    materials: Vec<Handle<StandardMaterial>>,
}

/// Tracks loaded chunks around the swimmer.
#[derive(Resource, Default)]
pub struct ChunkManager {
    loaded: HashMap<IVec2, ChunkRecord>,
    player_chunk: Option<IVec2>,
    fog_biome: Option<Biome>,
}

/// Deterministic biome per chunk; weighted roll decides the mix.
/// Roll cuts in percent: reef is common, deep is rare.
const REEF_CUT: u64 = 26;
const KELP_CUT: u64 = 48;
const FISHERY_CUT: u64 = 68;
const SAND_CUT: u64 = 85;

fn biome_of(seed: u64, key: IVec2) -> Biome {
    let roll = chunk_hash(seed, key) % 100;
    match roll {
        0..REEF_CUT => Biome::Reef,
        REEF_CUT..KELP_CUT => Biome::Kelp,
        KELP_CUT..FISHERY_CUT => Biome::Fishery,
        FISHERY_CUT..SAND_CUT => Biome::Sand,
        _ => Biome::Deep,
    }
}

/// Hash mixing world seed and chunk key into a chunk seed.
fn chunk_hash(seed: u64, key: IVec2) -> u64 {
    let mut h = seed ^ MIX_A;
    h = (h ^ key.x as u64).wrapping_mul(MIX_B);
    h = h ^ (key.y as u64).wrapping_add(MIX_C);
    h ^= h >> 29;
    h = h.wrapping_mul(MIX_B);
    h ^= h >> 32;
    h
}

/// Chunk key containing a world position.
fn chunk_key(x: f32, z: f32) -> IVec2 {
    IVec2::new((x / CHUNK).floor() as i32, (z / CHUNK).floor() as i32)
}

/// Smoothstep for border blending.
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Bed height from one biome's spec at a world position.
fn height_from(biome: Biome, seed: u32, x: f32, z: f32) -> f32 {
    let look = biome.look();
    let p = Vec3::new(x, 0.0, z);
    let base = look.bias + terrain::fbm(seed ^ biome.salt(), p * BED_FREQ, 3) * look.amp;
    // Ridged detail so the bed never reads smooth.
    let ridge = (1.0 - terrain::fbm(seed ^ RIDGE_SEED, p * RIDGE_FREQ, 2).abs()) * RIDGE_AMP;
    base + ridge
}

/// Bed height at a world position; biomes blend across borders.
fn bed_height(seed: u64, x: f32, z: f32) -> f32 {
    let gx = x / CHUNK;
    let gz = z / CHUNK;
    let cx = gx.floor() as i32;
    let cz = gz.floor() as i32;
    // Bilinear weights make the field continuous everywhere.
    let fx = smooth(gx - cx as f32);
    let fz = smooth(gz - cz as f32);
    let s = seed as u32;
    let h00 = height_from(biome_of(seed, IVec2::new(cx, cz)), s, x, z);
    let h10 = height_from(biome_of(seed, IVec2::new(cx + 1, cz)), s, x, z);
    let h01 = height_from(biome_of(seed, IVec2::new(cx, cz + 1)), s, x, z);
    let h11 = height_from(biome_of(seed, IVec2::new(cx + 1, cz + 1)), s, x, z);
    let hx0 = h00 + (h10 - h00) * fx;
    let hx1 = h01 + (h11 - h01) * fx;
    hx0 + (hx1 - hx0) * fz
}

/// Build one chunk's bed mesh: a flat-shaded heightfield grid.
fn chunk_bed_mesh(seed: u64, key: IVec2) -> Mesh {
    let step = CHUNK / CHUNK_RES as f32;
    let ox = key.x as f32 * CHUNK;
    let oz = key.y as f32 * CHUNK;
    // Shared vertex grid, sampled once for heights.
    let mut grid: Vec<[f32; 3]> = Vec::with_capacity((CHUNK_RES + 1) * (CHUNK_RES + 1));
    for j in 0..=CHUNK_RES {
        for i in 0..=CHUNK_RES {
            let x = i as f32 * step;
            let z = j as f32 * step;
            let y = bed_height(seed, ox + x, oz + z);
            grid.push([x, y, z]);
        }
    }

    // Flat per-face normals need unshared vertices: expand each triangle so
    // positions, normals and colors all carry the same per-corner count.
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for j in 0..CHUNK_RES {
        for i in 0..CHUNK_RES {
            let a = j * (CHUNK_RES + 1) + i;
            let b = a + 1;
            let c = a + CHUNK_RES + 1;
            let d = c + 1;
            // Same winding as the ceiling grid: upward faces.
            for tri in [[a, c, b], [b, c, d]] {
                let p0 = Vec3::from_array(grid[tri[0]]);
                let p1 = Vec3::from_array(grid[tri[1]]);
                let p2 = Vec3::from_array(grid[tri[2]]);
                let n = (p1 - p0).cross(p2 - p0);
                let n = if n.length_squared() > 1e-12 {
                    n.normalize()
                } else {
                    Vec3::Y
                };
                let base = positions.len() as u32;
                positions.push(grid[tri[0]]);
                positions.push(grid[tri[1]]);
                positions.push(grid[tri[2]]);
                normals.extend([n.to_array(); 3]);
                indices.extend([base, base + 1, base + 2]);
            }
        }
    }

    let biome = biome_of(seed, key);
    let colors = bed_colors(seed, biome, &positions);

    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_indices(Indices::U32(indices))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// Per-vertex tint by height plus noise mottling, per biome palette.
fn bed_colors(seed: u64, biome: Biome, positions: &[[f32; 3]]) -> Vec<[f32; 4]> {
    let look = biome.look();
    let floor_y = look.bias - look.amp;
    let crest_y = look.bias + look.amp * 0.6;
    positions
        .iter()
        .map(|p| {
            let t = ((p[1] - floor_y) / (crest_y - floor_y)).clamp(0.0, 1.0);
            // Mottling keeps big faces from reading flat.
            let n = terrain::fbm(seed as u32 ^ MOTTLE_SEED, Vec3::from(*p) * 0.06, 2) * 0.5 + 0.5;
            let mottle = 0.8 + 0.4 * n;
            let mix = |a: f32, b: f32| (a + (b - a) * t) * mottle;
            [
                mix(look.deep[0], look.crest[0]),
                mix(look.deep[1], look.crest[1]),
                mix(look.deep[2], look.crest[2]),
                1.0,
            ]
        })
        .collect()
}

/// Rejection-sample a spread-out spot inside one chunk.
fn chunk_spot(rng: &mut impl Rng, origin: Vec3, gap: f32, taken: &mut Vec<Vec2>) -> Vec2 {
    for _ in 0..40 {
        let p = origin.xz() + Vec2::new(rng.random_range(0.0..CHUNK), rng.random_range(0.0..CHUNK));
        if taken.iter().all(|q| (p - *q).length() >= gap) {
            taken.push(p);
            return p;
        }
    }
    let p = origin.xz() + Vec2::new(rng.random_range(0.0..CHUNK), rng.random_range(0.0..CHUNK));
    taken.push(p);
    p
}

/// Build and stock one chunk: bed mesh, flora, maybe fish.
fn build_chunk(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    seed: u64,
    assets: &BirdAssets,
    key: IVec2,
) -> ChunkRecord {
    let biome = biome_of(seed, key);
    let origin = Vec3::new(key.x as f32 * CHUNK, 0.0, key.y as f32 * CHUNK);
    let mut rng = StdRng::seed_from_u64(chunk_hash(seed, key) ^ FLORA_SALT);
    let mut record = ChunkRecord::default();

    // Bed mesh: white base, tint lives in vertex colors.
    let bed_mesh = mesh_assets.add(chunk_bed_mesh(seed, key));
    let bed_mat = mat_assets.add(StandardMaterial {
        base_color: Color::srgb(1.0, 1.0, 1.0),
        double_sided: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(bed_mesh.clone()),
        MeshMaterial3d(bed_mat.clone()),
        Transform::from_translation(origin),
        ChunkBound(key),
    ));
    record.meshes.push(bed_mesh);
    record.materials.push(bed_mat);

    stock_flora(commands, mesh_assets, mat_assets, seed, key, origin, biome, &mut rng, &mut record);
    stock_fish(commands, assets, seed, origin, biome, &mut rng, key);
    record
}

/// Plant the biome's dressing on the chunk bed.
fn stock_flora(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    seed: u64,
    key: IVec2,
    origin: Vec3,
    biome: Biome,
    rng: &mut impl Rng,
    record: &mut ChunkRecord,
) {
    let mut taken: Vec<Vec2> = Vec::new();
    let bed = |x: f32, z: f32| bed_height(seed, x, z);

    match biome {
        Biome::Reef => {
            for _ in 0..4 {
                let p = chunk_spot(rng, origin, 30.0, &mut taken);
                spawn_coral(commands, mesh_assets, mat_assets, rng, p, bed(p.x, p.y), key, record);
            }
            for _ in 0..3 {
                let p = chunk_spot(rng, origin, 24.0, &mut taken);
                spawn_anemone(commands, mesh_assets, mat_assets, rng, p, bed(p.x, p.y), key, record);
            }
            spawn_boulders(commands, mesh_assets, mat_assets, rng, origin, 2, bed, key, record);
        }
        Biome::Kelp => {
            for _ in 0..2 {
                let p = chunk_spot(rng, origin, 60.0, &mut taken);
                spawn_kelp_grove(commands, mesh_assets, mat_assets, rng, p, bed(p.x, p.y), key, record);
            }
            spawn_blades(commands, mesh_assets, mat_assets, rng, origin, 8, bed, key, record);
        }
        Biome::Fishery => {
            for _ in 0..2 {
                let p = chunk_spot(rng, origin, 60.0, &mut taken);
                spawn_wreck(commands, mesh_assets, mat_assets, rng, p, bed(p.x, p.y), key, record);
            }
            let p = chunk_spot(rng, origin, 40.0, &mut taken);
            spawn_ring(commands, mesh_assets, mat_assets, rng, p, bed(p.x, p.y), key, record);
        }
        Biome::Sand => {
            spawn_blades(commands, mesh_assets, mat_assets, rng, origin, 6, bed, key, record);
            spawn_boulders(commands, mesh_assets, mat_assets, rng, origin, 1, bed, key, record);
        }
        Biome::Deep => {
            spawn_boulders(commands, mesh_assets, mat_assets, rng, origin, 2, bed, key, record);
            let p = chunk_spot(rng, origin, 24.0, &mut taken);
            spawn_anemone(commands, mesh_assets, mat_assets, rng, p, bed(p.x, p.y), key, record);
            spawn_coral(commands, mesh_assets, mat_assets, rng, origin.xz(), bed(origin.x, origin.z), key, record);
        }
    }
}

/// Muted coral palette shared with the aquarium.
const CORAL_COLORS: [Color; 3] = [
    Color::srgb(0.62, 0.32, 0.34),
    Color::srgb(0.68, 0.48, 0.3),
    Color::srgb(0.48, 0.3, 0.42),
];

/// Spawn one L-system coral colony on the bed.
fn spawn_coral(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    rng: &mut impl Rng,
    xz: Vec2,
    bed_y: f32,
    key: IVec2,
    record: &mut ChunkRecord,
) {
    let mesh = crate::flora::coral_mesh(mesh_assets, rng);
    let mat = mat_assets.add(StandardMaterial {
        base_color: CORAL_COLORS[rng.random_range(0..CORAL_COLORS.len())],
        double_sided: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform {
            translation: Vec3::new(xz.x, bed_y - 0.5, xz.y),
            rotation: Quat::from_rotation_y(rng.random_range(0.0..core::f32::consts::TAU)),
            scale: Vec3::splat(rng.random_range(3.5..7.0)),
            ..default()
        },
        ChunkBound(key),
    ));
    record.meshes.push(mesh);
    record.materials.push(mat);
}

/// Bioluminescent anemone palette: teal and rose.
const ANEMONE_COLORS: [(Color, Color); 2] = [
    (Color::srgb(0.15, 0.45, 0.42), Color::srgb(0.05, 0.16, 0.15)),
    (Color::srgb(0.5, 0.25, 0.35), Color::srgb(0.18, 0.09, 0.12)),
];

/// Spawn one anemone colony with sway.
fn spawn_anemone(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    rng: &mut impl Rng,
    xz: Vec2,
    bed_y: f32,
    key: IVec2,
    record: &mut ChunkRecord,
) {
    let mesh = crate::flora::anemone_mesh(mesh_assets);
    let (color, emissive) = ANEMONE_COLORS[rng.random_range(0..ANEMONE_COLORS.len())];
    let mat = mat_assets.add(StandardMaterial {
        base_color: color,
        emissive: emissive.into(),
        double_sided: true,
        ..default()
    });
    let axis = Vec3::new(rng.random_range(-1.0..1.0), 0.0, rng.random_range(-1.0..1.0));
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform {
            translation: Vec3::new(xz.x, bed_y - 0.3, xz.y),
            scale: Vec3::splat(rng.random_range(2.0..4.5)),
            ..default()
        },
        ChunkBound(key),
        scenery::Sway {
            axis: axis.normalize_or(Vec3::X),
            lean: Quat::IDENTITY,
            phase: rng.random_range(0.0..core::f32::consts::TAU),
            amp: 0.05,
            speed: rng.random_range(0.4..0.9),
        },
    ));
    record.meshes.push(mesh);
    record.materials.push(mat);
}

/// Squashed boulders half-buried in the bed.
fn spawn_boulders(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    rng: &mut impl Rng,
    origin: Vec3,
    count: usize,
    bed: impl Fn(f32, f32) -> f32,
    key: IVec2,
    record: &mut ChunkRecord,
) {
    let mesh = mesh_assets.add(Sphere::default());
    let mat = mat_assets.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.25, 0.28),
        ..default()
    });
    for _ in 0..count {
        let x = origin.x + rng.random_range(0.0..CHUNK);
        let z = origin.z + rng.random_range(0.0..CHUNK);
        let scale = rng.random_range(2.0..6.0);
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform {
                translation: Vec3::new(x, bed(x, z) + scale * 0.2, z),
                scale: Vec3::new(scale, scale * 0.6, scale),
                ..default()
            },
            ChunkBound(key),
        ));
    }
    record.meshes.push(mesh);
    record.materials.push(mat);
}

/// Thin kelp blades rooted on the sand.
fn spawn_blades(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    rng: &mut impl Rng,
    origin: Vec3,
    count: usize,
    bed: impl Fn(f32, f32) -> f32,
    key: IVec2,
    record: &mut ChunkRecord,
) {
    let mesh = mesh_assets.add(Cylinder::default());
    let mat = mat_assets.add(StandardMaterial {
        base_color: Color::srgb(0.1, 0.32, 0.24),
        ..default()
    });
    for _ in 0..count {
        let x = origin.x + rng.random_range(0.0..CHUNK);
        let z = origin.z + rng.random_range(0.0..CHUNK);
        let height = rng.random_range(10.0..22.0);
        let lean = Vec3::new(rng.random_range(-0.18..0.18), 0.0, rng.random_range(-0.18..0.18));
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform {
                translation: Vec3::new(x, bed(x, z) + height / 2.0, z),
                rotation: Quat::from_axis_angle(lean.normalize_or_zero(), lean.length()),
                scale: Vec3::new(1.2, height, 1.2),
                ..default()
            },
            ChunkBound(key),
        ));
    }
    record.meshes.push(mesh);
    record.materials.push(mat);
}

/// Giant kelp groves reaching from bed to surface.
fn spawn_kelp_grove(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    rng: &mut impl Rng,
    xz: Vec2,
    bed_y: f32,
    key: IVec2,
    record: &mut ChunkRecord,
) {
    let mesh = scenery::kelp_stalk(mesh_assets);
    let mat = mat_assets.add(StandardMaterial {
        base_color: Color::srgb(0.2, 0.3, 0.19),
        ..default()
    });
    let spread = rng.random_range(5.0..9.0);
    let top = WATER_SURFACE - 2.0;
    for _ in 0..rng.random_range(6..10) {
        let ox = xz.x + rng.random_range(-spread..spread);
        let oz = xz.y + rng.random_range(-spread..spread);
        let height = (top - bed_y) * rng.random_range(0.9..1.0);
        let radius = rng.random_range(2.5..4.5);
        let axis = Vec3::new(rng.random_range(-1.0..1.0), 0.0, rng.random_range(-1.0..1.0));
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform {
                translation: Vec3::new(ox, bed_y - 3.0, oz),
                scale: Vec3::new(radius, height, radius),
                ..default()
            },
            ChunkBound(key),
            scenery::Sway {
                axis: axis.normalize_or(Vec3::X),
                lean: Quat::from_axis_angle(
                    axis.normalize_or(Vec3::X),
                    rng.random_range(0.05..0.16) * if rng.random_bool(0.5) { 1.0 } else { -1.0 },
                ),
                phase: rng.random_range(0.0..core::f32::consts::TAU),
                amp: rng.random_range(0.03..0.07),
                speed: rng.random_range(0.5..1.1),
            },
        ));
    }
    record.meshes.push(mesh);
    record.materials.push(mat);
}

/// Broken columns half-buried in the silt.
fn spawn_wreck(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    rng: &mut impl Rng,
    xz: Vec2,
    bed_y: f32,
    key: IVec2,
    record: &mut ChunkRecord,
) {
    let mesh = scenery::rocky_cylinder(mesh_assets);
    let mat = mat_assets.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.22, 0.2),
        ..default()
    });
    let radius = rng.random_range(3.0..5.0);
    let height = rng.random_range(12.0..22.0);
    let axis = Vec3::new(rng.random_range(-1.0..1.0), 0.0, rng.random_range(-1.0..1.0));
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform {
            translation: Vec3::new(xz.x, bed_y + height * 0.3, xz.y),
            rotation: Quat::from_axis_angle(axis.normalize_or(Vec3::X), rng.random_range(0.25..0.6)),
            scale: Vec3::new(radius * 2.0, height, radius * 2.0),
            ..default()
        },
        ChunkBound(key),
    ));
    record.meshes.push(mesh);
    record.materials.push(mat);
}

/// Standing stone rings, tilted like the aquarium's.
fn spawn_ring(
    commands: &mut Commands,
    mesh_assets: &mut Assets<Mesh>,
    mat_assets: &mut Assets<StandardMaterial>,
    rng: &mut impl Rng,
    xz: Vec2,
    bed_y: f32,
    key: IVec2,
    record: &mut ChunkRecord,
) {
    let mesh = mesh_assets.add(TorusMeshBuilder::new(12.0, 16.0).build());
    let mat = mat_assets.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.22, 0.23),
        ..default()
    });
    let rotation = Quat::from_rotation_x(core::f32::consts::FRAC_PI_2)
        * Quat::from_rotation_y(rng.random_range(0.0..core::f32::consts::TAU))
        * Quat::from_rotation_z(rng.random_range(-0.35..0.35));
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform {
            translation: Vec3::new(xz.x, bed_y + rng.random_range(8.0..20.0), xz.y),
            rotation,
            ..default()
        },
        ChunkBound(key),
    ));
    record.meshes.push(mesh);
    record.materials.push(mat);
}

/// Stock one chunk's fish school, anchored at its centre.
fn stock_fish(
    commands: &mut Commands,
    assets: &BirdAssets,
    seed: u64,
    origin: Vec3,
    biome: Biome,
    rng: &mut impl Rng,
    key: IVec2,
) {
    let count = biome.look().fish;
    let centre_bed = bed_height(seed, origin.x + CHUNK * 0.5, origin.z + CHUNK * 0.5);
    let anchor = Vec3::new(
        origin.x + CHUNK * 0.5,
        centre_bed + 22.0,
        origin.z + CHUNK * 0.5,
    );
    for _ in 0..count {
        let x = origin.x + rng.random_range(0.0..CHUNK);
        let z = origin.z + rng.random_range(0.0..CHUNK);
        let bed = bed_height(seed, x, z);
        let top = (WATER_SURFACE - 6.0).max(bed + 12.0);
        let y = bed + 5.0 + rng.random_range(0.0..(top - bed - 5.0));
        let idx = rng.random_range(0..assets.fish_materials.len());
        let scale = EXPLORE_FISH_SCALE * rng.random_range(0.85..1.2);
        let dir = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-0.2..0.2),
            rng.random_range(-1.0..1.0),
        );
        commands.spawn((
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.fish_materials[idx].clone()),
            Transform::from_translation(Vec3::new(x, y, z)).with_scale(Vec3::splat(scale)),
            Velocity(dir.normalize_or_zero() * rng.random_range(6.0..14.0)),
            Swimmer {
                anchor,
                radius: CHUNK * SCHOOL_RADIUS,
                phase: rng.random_range(0.0..core::f32::consts::TAU),
            },
            ChunkBound(key),
        ));
    }
}

/// Stream chunks around the swimmer; restock fog on biome change.
pub fn stream_chunks(
    mut commands: Commands,
    mut mesh_assets: ResMut<Assets<Mesh>>,
    mut mat_assets: ResMut<Assets<StandardMaterial>>,
    mut chunks: ResMut<ChunkManager>,
    mode: Res<WorldMode>,
    assets: Res<BirdAssets>,
    camera: Single<&Transform, With<Camera3d>>,
    owned: Query<(Entity, &ChunkBound)>,
    mut fog_camera: Single<(&mut Camera, &mut DistanceFog)>,
    mut lights: Query<&mut AmbientLight>,
) {
    let key = chunk_key(camera.translation.x, camera.translation.z);
    if chunks.player_chunk == Some(key) {
        return;
    }

    // Unload chunks outside the view radius.
    let far: Vec<IVec2> = chunks
        .loaded
        .keys()
        .filter(|k| far_away(k, key))
        .copied()
        .collect();
    for k in &far {
        for (entity, bound) in &owned {
            if bound.0 == *k {
                commands.entity(entity).despawn();
            }
        }
        if let Some(record) = chunks.loaded.remove(k) {
            for h in record.meshes {
                mesh_assets.remove(&h);
            }
            for h in record.materials {
                mat_assets.remove(&h);
            }
        }
    }

    // Load the view around the swimmer.
    for dz in -VIEW_RADIUS..=VIEW_RADIUS {
        for dx in -VIEW_RADIUS..=VIEW_RADIUS {
            let k = IVec2::new(key.x + dx, key.y + dz);
            if chunks.loaded.contains_key(&k) {
                continue;
            }
            let record = build_chunk(
                &mut commands,
                &mut mesh_assets,
                &mut mat_assets,
                mode.seed,
                &assets,
                k,
            );
            chunks.loaded.insert(k, record);
        }
    }

    // Fog, water tint and ambient light follow the biome.
    let biome = biome_of(mode.seed, key);
    if chunks.fog_biome != Some(biome) {
        let look = biome.look();
        fog_camera.0.clear_color = look.fog.into();
        fog_camera.1.color = look.fog;
        fog_camera.1.falloff = FogFalloff::Linear {
            start: look.fog_start,
            end: look.fog_end,
        };
        for mut light in &mut lights {
            light.brightness = look.ambient;
        }
        chunks.fog_biome = Some(biome);
    }
    chunks.player_chunk = Some(key);
}

/// Chebyshev distance test against the view radius.
fn far_away(key: &IVec2, player: IVec2) -> bool {
    let dx = (key.x - player.x).abs();
    let dz = (key.y - player.y).abs();
    dx.max(dz) > VIEW_RADIUS
}

/// First-person swim controls: WASD, Space rise, Shift sink.
pub fn swim_camera(
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse_motion: MessageReader<MouseMotion>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut look: ResMut<SwimLook>,
    mode: Res<WorldMode>,
    ui: Res<UiState>,
    time: Res<Time>,
) {
    // Look only while the menu does not own the pointer.
    if ui.menu_open {
        mouse_motion.read();
        return;
    }
    for ev in mouse_motion.read() {
        look.yaw -= ev.delta.x * LOOK_SENS;
        look.pitch = (look.pitch - ev.delta.y * LOOK_SENS).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }
    camera.rotation = Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch, 0.0);

    let forward = -(camera.rotation * Vec3::Z);
    let right = camera.rotation * Vec3::X;
    let mut wish = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        wish += forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        wish -= forward;
    }
    if keys.pressed(KeyCode::KeyD) {
        wish += right;
    }
    if keys.pressed(KeyCode::KeyA) {
        wish -= right;
    }
    if keys.pressed(KeyCode::Space) {
        wish += Vec3::Y;
    }
    if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ControlLeft) {
        wish -= Vec3::Y;
    }
    if wish.length_squared() > 1e-6 {
        wish = wish.normalize() * SWIM_SPEED;
    }

    let dt = time.delta_secs();
    look.velocity = look.velocity.lerp(wish, (SWIM_SMOOTH * dt).min(1.0));
    camera.translation += look.velocity * dt;

    // Keep the swimmer inside the water column.
    let bed = bed_height(mode.seed, camera.translation.x, camera.translation.z);
    camera.translation.y = camera.translation
        .y
        .clamp(bed + BED_MARGIN, WATER_SURFACE - SURFACE_MARGIN);
}

/// School swimming: separation, alignment, anchor hold, bed dodge.
pub fn swim_fish(
    mut q: Query<(Entity, &mut Velocity, &mut Transform, &Swimmer)>,
    mode: Res<WorldMode>,
    time: Res<Time>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    // Snapshot positions so fish read without borrow clashes.
    let snapshot: Vec<(Entity, Vec3, Vec3)> = q
        .iter()
        .map(|(e, v, tr, _)| (e, tr.translation, v.0))
        .collect();

    for (entity, mut velocity, mut transform, swimmer) in &mut q {
        let pos = transform.translation;
        let mut separation = Vec3::ZERO;
        let mut alignment = Vec3::ZERO;
        let mut neighbours = 0;
        for &(other, other_pos, other_vel) in &snapshot {
            if other == entity {
                continue;
            }
            let delta = pos - other_pos;
            let dist = delta.length();
            if dist <= 0.0 || dist > FISH_PERCEPTION {
                continue;
            }
            if dist < FISH_SEPARATION {
                separation += delta / (dist * dist);
            }
            alignment += other_vel;
            neighbours += 1;
        }

        let mut steer = Vec3::ZERO;
        if neighbours > 0 {
            steer += separation * SEP_FORCE;
            steer += (alignment / neighbours as f32).normalize_or_zero() * ALIGN_FORCE;
        }

        // Anchor containment keeps schools inside their chunk.
        let to_anchor = swimmer.anchor - pos;
        let dist = to_anchor.length();
        if dist > swimmer.radius {
            let urgency = ((dist - swimmer.radius) / swimmer.radius).min(2.0);
            steer += to_anchor.normalize_or_zero() * ANCHOR_PULL * urgency;
        }

        // Wander keeps schools drifting rather than static.
        steer += Vec3::new(
            (t * 0.7 + swimmer.phase).sin(),
            (t * 0.5 + swimmer.phase * 2.0).cos() * 0.3,
            (t * 0.9 + swimmer.phase * 3.0).sin(),
        ) * WANDER_FORCE;

        // Bed dodge: push up near the seabed.
        let bed = bed_height(mode.seed, pos.x, pos.z);
        if pos.y < bed + FISH_BED_MARGIN {
            steer += Vec3::Y * BED_FORCE;
        }

        velocity.0 += steer * dt;
        velocity.0 = velocity
            .0
            .clamp_length_min(FISH_MIN_SPEED)
            .clamp_length_max(FISH_MAX_SPEED);
        transform.translation += velocity.0 * dt;

        // Hard clamps: bed and surface.
        let bed = bed_height(mode.seed, transform.translation.x, transform.translation.z);
        transform.translation.y = transform.translation
            .y
            .clamp(bed + 2.0, WATER_SURFACE - 4.0);

        // Orient along velocity; mesh forward is +Z, no roll.
        if velocity.0.length_squared() > 1e-6 {
            let forward = velocity.0.normalize();
            let right = Vec3::Y.cross(forward);
            let right = if right.length_squared() < 1e-6 {
                Vec3::X
            } else {
                right.normalize()
            };
            let up = forward.cross(right);
            transform.rotation = Quat::from_mat3(&Mat3::from_cols(right, up, forward));
        }
    }
}

/// Cursor follows the mode: locked while swimming, free for menus.
pub fn grab_cursor(
    mode: Res<WorldMode>,
    ui: Res<UiState>,
    mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let grab = mode.explore && !ui.menu_open;
    for mut cursor in &mut cursors {
        cursor.grab_mode = if grab {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
    }
}

/// Wipe the world except camera, window, lights and gamepads.
/// With<Transform> spares resource entities: they carry no Transform,
/// while every world prop does. Cameras and lights keep their Transform,
/// so the Without guards spare those too.
fn wipe(commands: &mut Commands) {
    commands.despawn_all::<(
        With<Transform>,
        Without<Camera3d>,
        Without<Window>,
        Without<DirectionalLight>,
        Without<AmbientLight>,
        Without<Gamepad>,
    )>();
    // The ocean has no tank bed; drop the resource so the menu's
    // Option<ResMut<Terrain>> goes None and hides the Terrain panel.
    commands.remove_resource::<terrain::Terrain>();
}

/// Apply a mode switch: wipe, then build the target world.
pub fn apply_mode(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ray_materials: ResMut<Assets<GodrayMaterial>>,
    mut mode: ResMut<WorldMode>,
    mut chunks: ResMut<ChunkManager>,
    mut look: ResMut<SwimLook>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut fog: Single<(&mut Camera, &mut DistanceFog)>,
    mut lights: Query<&mut AmbientLight>,
) {
    if !mode.dirty {
        return;
    }
    mode.dirty = false;
    wipe(&mut commands);
    // The wipe removed every chunk entity; free their assets and reset.
    for (_, record) in chunks.loaded.drain() {
        for h in record.meshes {
            meshes.remove(&h);
        }
        for h in record.materials {
            materials.remove(&h);
        }
    }
    chunks.player_chunk = None;
    chunks.fog_biome = None;

    if mode.explore {
        // Fresh ocean: pose the swimmer; chunks stream in on demand.
        look.yaw = 0.0;
        look.pitch = -0.1;
        look.velocity = Vec3::ZERO;
        let x = CHUNK * 0.5;
        let bed = bed_height(mode.seed, x, x);
        let y = (bed + SPAWN_HEIGHT).min(WATER_SURFACE - SURFACE_MARGIN);
        camera.translation = Vec3::new(x, y, x);
        camera.rotation = Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch, 0.0);
    } else {
        // Rebuild the tank world from scratch.
        build_aquarium_world(&mut commands, &mut meshes, &mut materials, &mut ray_materials);
        camera.translation = Vec3::new(0.0, 0.0, sim::TANK_HALF.z + 115.0);
        camera.look_at(Vec3::ZERO, Vec3::Y);
        // The explore biome's fog and light would otherwise linger.
        fog.0.clear_color = sim::TANK_FOG.into();
        fog.1.color = sim::TANK_FOG;
        fog.1.falloff = FogFalloff::Linear {
            start: sim::TANK_FOG_START,
            end: sim::TANK_FOG_END,
        };
        for mut light in &mut lights {
            light.brightness = sim::TANK_AMBIENT;
        }
    }
}

/// Build the full aquarium: bed, dressing, atmosphere, ambient life.
fn build_aquarium_world(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    ray_materials: &mut Assets<GodrayMaterial>,
) {
    let terrain = terrain::build(commands, meshes, materials);
    scenery::init(commands, meshes, materials, &terrain);
    scenery::water_volume(commands, meshes, materials);
    atmosphere::build(commands, meshes, ray_materials, materials);
    bubbles::build(commands, meshes, materials);
    motes::build(commands, meshes, materials);
    plankton::build_assets(commands, meshes, materials);
    fauna::build(commands, meshes, materials);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bed height stays continuous across chunk borders.
    #[test]
    fn bed_height_is_continuous() {
        let seed = 42;
        let eps = 0.5;
        // Sample right across the x = CHUNK border.
        let left = bed_height(seed, CHUNK - eps, 100.0);
        let right = bed_height(seed, CHUNK + eps, 100.0);
        assert!((left - right).abs() < 1.0, "seam jump: {left} vs {right}");
        // Same across the z border.
        let top = bed_height(seed, 100.0, CHUNK - eps);
        let bottom = bed_height(seed, 100.0, CHUNK + eps);
        assert!((top - bottom).abs() < 1.0, "seam jump: {top} vs {bottom}");
    }

    /// Chunk bed meshes emit triangles.
    #[test]
    fn chunk_mesh_has_triangles() {
        let mesh = chunk_bed_mesh(7, IVec2::ZERO);
        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("no indices");
        };
        assert!(idx.len() >= 3);
    }
}
