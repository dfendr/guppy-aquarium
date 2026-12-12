//! Seabed terrain: a noise SDF meshed by marching cubes.
//! The MC kernel is a port of Seb Lague's MarchingCubes.compute;
//! the tables live in mc_tables. Density is negative inside rock,
//! so the cube index bits follow his `corner.w < isoLevel` test.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, Mesh, PrimitiveTopology},
    prelude::*,
};
use rand::{Rng, SeedableRng, rngs::StdRng};

use crate::sim::TANK_HALF;

/// Voxel edge length in world units.
const CELL: f32 = 3.5;
/// Iso level; rock is the density < ISO half-space.
const ISO: f32 = 0.0;
/// Fixed seeds mixing the bed shape, so mound and ridge fields
/// stay distinct per bed seed.
const RIDGE_SEED: u32 = 0x1234_abcd;
const TEX_SEED: u32 = 0x77aa_1234;
/// Min gap between mound centres; hills never stack.
const MOUND_GAP: f32 = 70.0;
/// Grotto chambers carved into the bed.
const GROTTO_COUNT: usize = 3;
/// Depth band under the rock surface where the push starts.
const TERRAIN_MARGIN: f32 = 2.5;
/// Push strength along the rock normal when near or inside rock.
const TERRAIN_FORCE: f32 = 70.0;

#[derive(Clone)]
struct Chamber {
    center: Vec3,
    radii: Vec3,
}

#[derive(Clone)]
struct Tunnel {
    points: Vec<Vec3>,
    radius: f32,
}

/// Mound bump: centre, amplitude, sigma.
type Mound = (Vec2, f32, f32);

#[derive(Resource, Clone)]
pub struct Terrain {
    /// Bed shape seed; Refresh rerolls it.
    bed_seed: u32,
    /// Cave layout seed; "New caves" rerolls it.
    cave_seed: u32,
    pub carve_caves: bool,
    mounds: Vec<Mound>,
    chambers: Vec<Chamber>,
    tunnels: Vec<Tunnel>,
    mesh: Handle<Mesh>,
}

/// Seeded value-noise hash to [0, 1).
fn hash01(seed: u32, x: i32, y: i32, z: i32) -> f32 {
    let mut h = seed
        .wrapping_add((x as u32).wrapping_mul(374761393))
        .wrapping_add((y as u32).wrapping_mul(668265263))
        .wrapping_add((z as u32).wrapping_mul(1440670441));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h >> 8) as f32 / 16777216.0
}

/// Trilinear value noise in [-1, 1]; quintic fade smooths cells.
fn value_noise(seed: u32, p: Vec3) -> f32 {
    let cell = p.floor();
    let t = p - cell;
    let f = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let i = cell.as_ivec3();
    let (x, y, z) = (i.x, i.y, i.z);

    let c000 = hash01(seed, x, y, z);
    let c100 = hash01(seed, x + 1, y, z);
    let c010 = hash01(seed, x, y + 1, z);
    let c110 = hash01(seed, x + 1, y + 1, z);
    let c001 = hash01(seed, x, y, z + 1);
    let c101 = hash01(seed, x + 1, y, z + 1);
    let c011 = hash01(seed, x, y + 1, z + 1);
    let c111 = hash01(seed, x + 1, y + 1, z + 1);

    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = mix(c000, c100, f.x);
    let x10 = mix(c010, c110, f.x);
    let x01 = mix(c001, c101, f.x);
    let x11 = mix(c011, c111, f.x);
    let y0 = mix(x00, x10, f.y);
    let y1 = mix(x01, x11, f.y);
    mix(y0, y1, f.z) * 2.0 - 1.0
}

/// Fractal sum of value noise, roughly [-1, 1].
pub(crate) fn fbm(seed: u32, p: Vec3, octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut norm = 0.0;
    let mut freq = 1.0;
    for i in 0..octaves {
        sum += value_noise(seed.wrapping_add(i.wrapping_mul(0x9e37_79b1)), p * freq) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/// Mound bumps spread apart: rejection sampling keeps hills from
/// stacking into one uneven ridge.
fn mound_layout(seed: u32) -> Vec<Mound> {
    let mut rng = StdRng::seed_from_u64(seed as u64);
    let mut centres: Vec<Vec2> = Vec::new();
    (0..4)
        .filter_map(|_| {
            for _ in 0..40 {
                let centre = Vec2::new(
                    rng.random_range(-TANK_HALF.x + 35.0..TANK_HALF.x - 35.0),
                    rng.random_range(-TANK_HALF.z + 30.0..TANK_HALF.z - 30.0),
                );
                if centres.iter().all(|o| (centre - *o).length() >= MOUND_GAP) {
                    centres.push(centre);
                    return Some((
                        centre,
                        rng.random_range(14.0..26.0),
                        rng.random_range(18.0..30.0),
                    ));
                }
            }
            None
        })
        .collect()
}

/// Build the bed, carve caves, mesh it, spawn it, insert it.
pub fn build(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> Terrain {
    let bed_seed = rand::rng().random();
    let mut terrain = Terrain {
        bed_seed,
        cave_seed: rand::rng().random(),
        carve_caves: true,
        mounds: mound_layout(bed_seed),
        chambers: Vec::new(),
        tunnels: Vec::new(),
        mesh: Handle::default(),
    };
    terrain.build_caves();
    // Log the cave layout: helps spot grottos when verifying shots.
    if !terrain.chambers.is_empty() {
        let centers: Vec<Vec3> = terrain.chambers.iter().map(|c| c.center).collect();
        info!("grotto centres: {centers:?}");
    }
    let mesh = meshes.add(terrain.build_mesh());
    terrain.mesh = mesh.clone();
    let material = materials.add(StandardMaterial {
        // White base: the bed tint lives in the mesh vertex colors.
        base_color: Color::srgb(1.0, 1.0, 1.0),
        double_sided: true,
        ..default()
    });
    // Explicit identity Transform: the wipe keys off With<Transform> to
    // spare resource entities, so every world prop must carry one.
    commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::default()));
    commands.insert_resource(terrain.clone());
    terrain
}

impl Terrain {
    /// Reroll the bed shape, mounds and caves; mesh swaps in place.
    pub fn reroll(&mut self, meshes: &mut Assets<Mesh>) {
        self.bed_seed = rand::rng().random();
        self.mounds = mound_layout(self.bed_seed);
        self.regenerate(meshes);
    }

    /// Reshuffle caves and swap the mesh in place.
    pub fn regenerate(&mut self, meshes: &mut Assets<Mesh>) {
        self.build_caves();
        swap_mesh(self, meshes);
    }

    /// Reroll the cave seed, then regenerate.
    pub fn new_caves(&mut self, meshes: &mut Assets<Mesh>) {
        self.cave_seed = rand::rng().random();
        self.regenerate(meshes);
    }

    /// Bed height at (x, z); rock fills below it.
    pub fn surface(&self, x: f32, z: f32) -> f32 {
        let p = Vec3::new(x, 0.0, z);
        let mut h = -TANK_HALF.y + 6.0 + fbm(self.bed_seed, p * 0.012, 3) * 6.0;
        for (center, amp, sigma) in &self.mounds {
            let d2 = (Vec2::new(x, z) - *center).length_squared();
            h += amp * (-d2 / (2.0 * sigma * sigma)).exp();
        }
        // Ridged detail so the rock never reads smooth.
        h += (1.0 - fbm(self.bed_seed ^ RIDGE_SEED, p * 0.03, 2).abs()) * 2.0;
        h
    }

    /// Signed rock field; negative inside rock, positive in open water
    /// and cave voids. Same convention Seb's kernel tests against.
    pub fn density(&self, p: Vec3) -> f32 {
        let texture = fbm(self.bed_seed ^ TEX_SEED, p * 0.05, 2) * 2.5;
        let mut f = p.y - self.surface(p.x, p.z) + texture;
        if !self.carve_caves {
            return f;
        }
        for chamber in &self.chambers {
            let q = ((p.x - chamber.center.x) / chamber.radii.x).powi(2)
                + ((p.y - chamber.center.y) / chamber.radii.y).powi(2)
                + ((p.z - chamber.center.z) / chamber.radii.z).powi(2);
            // Positive inside the ellipsoid; max() carves the void.
            f = f.max((1.0 - q) * 8.0);
        }
        for tunnel in &self.tunnels {
            f = f.max(tunnel.radius - distance_to_path(p, &tunnel.points));
        }
        f
    }

    /// Outward gradient of the density field; collision push direction.
    pub fn normal(&self, p: Vec3) -> Vec3 {
        const EPS: f32 = 0.75;
        Vec3::new(
            self.density(p + Vec3::X * EPS) - self.density(p - Vec3::X * EPS),
            self.density(p + Vec3::Y * EPS) - self.density(p - Vec3::Y * EPS),
            self.density(p + Vec3::Z * EPS) - self.density(p - Vec3::Z * EPS),
        )
        .normalize_or_zero()
    }

    /// Collision push: along the rock normal near or inside rock.
    /// Inside rock the push doubles, so a stray swimmer works out.
    pub fn push(&self, p: Vec3) -> Vec3 {
        let depth = self.density(p);
        if depth >= TERRAIN_MARGIN {
            return Vec3::ZERO;
        }
        let urgency = (1.0 - depth / TERRAIN_MARGIN).max(0.0);
        let strength = if depth < 0.0 { urgency + 1.0 } else { urgency };
        self.normal(p) * TERRAIN_FORCE * strength
    }

    /// Carve grotto chambers and the covered tunnels between them.
    fn build_caves(&mut self) {
        self.chambers.clear();
        self.tunnels.clear();
        if !self.carve_caves {
            return;
        }
        let mut rng = StdRng::seed_from_u64(self.cave_seed as u64);

        // Grottos: crowns break the bed, so fish can dive in.
        for _ in 0..GROTTO_COUNT {
            let x = rng.random_range(-TANK_HALF.x + 30.0..TANK_HALF.x - 30.0);
            let z = rng.random_range(-TANK_HALF.z + 25.0..TANK_HALF.z - 25.0);
            let radii = Vec3::new(
                rng.random_range(12.0..20.0),
                rng.random_range(9.0..14.0),
                rng.random_range(12.0..20.0),
            );
            // Sink so the crown breaks the bed: a visible cave mouth.
            let center = Vec3::new(x, self.surface(x, z) - radii.y * 0.45, z);
            self.chambers.push(Chamber { center, radii });
        }

        // Covered tunnels link grotto pairs; the roof stays buried,
        // so each passage opens only into its grottos.
        for (a, b) in [(0, 1), (1, 2)] {
            let start = self.chambers[a].center;
            let end = self.chambers[b].center;
            let radius = rng.random_range(6.0..8.0);
            let mid_xz = (start.xz() + end.xz()) * 0.5;
            // Dip the midpoint so the roof clears the bed below.
            let mid = Vec3::new(mid_xz.x, self.surface(mid_xz.x, mid_xz.y) - radius - 4.0, mid_xz.y);
            self.tunnels.push(Tunnel {
                points: vec![start, mid, end],
                radius,
            });
        }
    }

    /// Marching cubes over the tank volume; port of Seb Lague's
    /// MarchingCubes.compute kernel.
    fn build_mesh(&self) -> Mesh {
        // Slab reaches the glass exactly; the cut edge hides in the wall.
        let min = Vec3::new(
            -TANK_HALF.x,
            -TANK_HALF.y - CELL * 5.0,
            -TANK_HALF.z,
        );
        let max = Vec3::new(TANK_HALF.x, 20.0, TANK_HALF.z);
        let nx = ((max.x - min.x) / CELL).ceil() as usize + 1;
        let ny = ((max.y - min.y) / CELL).ceil() as usize + 1;
        let nz = ((max.z - min.z) / CELL).ceil() as usize + 1;

        // Sample the density field: xyz plus density in w.
        let mut points: Vec<[f32; 4]> = Vec::with_capacity(nx * ny * nz);
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let p = min + Vec3::new(x as f32, y as f32, z as f32) * CELL;
                    points.push([p.x, p.y, p.z, self.density(p)]);
                }
            }
        }
        let idx = |x: usize, y: usize, z: usize| z * nx * ny + y * nx + x;

        let mut positions: Vec<[f32; 3]> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        // Voxels stop one point short: each cube reads its +1 neighbours.
        for z in 0..nz - 1 {
            for y in 0..ny - 1 {
                for x in 0..nx - 1 {
                    // Seb's eight corners: bottom ring, then top ring.
                    let corners = [
                        points[idx(x, y, z)],
                        points[idx(x + 1, y, z)],
                        points[idx(x + 1, y, z + 1)],
                        points[idx(x, y, z + 1)],
                        points[idx(x, y + 1, z)],
                        points[idx(x + 1, y + 1, z)],
                        points[idx(x + 1, y + 1, z + 1)],
                        points[idx(x, y + 1, z + 1)],
                    ];

                    // Cube index from the corner bits; 0 and 255 are
                    // all-inside / all-outside and emit no triangles.
                    let mut cube_index = 0usize;
                    for (i, corner) in corners.iter().enumerate() {
                        if corner[3] < ISO {
                            cube_index |= 1 << i;
                        }
                    }

                    let row = &crate::mc_tables::TRIANGULATION[cube_index];
                    let mut t = 0;
                    while row[t] != -1 {
                        let base = positions.len() as u32;
                        for k in 0..3 {
                            let edge = row[t + k] as usize;
                            let v1 = corners[crate::mc_tables::EDGE_A[edge]];
                            let v2 = corners[crate::mc_tables::EDGE_B[edge]];
                            // Linear interpolation to the iso crossing.
                            let s = (ISO - v1[3]) / (v2[3] - v1[3]);
                            positions.push([
                                v1[0] + (v2[0] - v1[0]) * s,
                                v1[1] + (v2[1] - v1[1]) * s,
                                v1[2] + (v2[2] - v1[2]) * s,
                            ]);
                        }
                        indices.extend_from_slice(&[base, base + 1, base + 2]);
                        t += 3;
                    }
                }
            }
        }

        // Flat per-face normals: rocky facets, no smoothing groups.
        let mut normals: Vec<[f32; 3]> = Vec::with_capacity(positions.len());
        for tri in positions.chunks(3) {
            let a = Vec3::from_array(tri[0]);
            let b = Vec3::from_array(tri[1]);
            let c = Vec3::from_array(tri[2]);
            let n = (b - a).cross(c - a);
            let n = if n.length_squared() > 1e-12 { n.normalize() } else { Vec3::Y };
            normals.extend([n.to_array(); 3]);
        }

        // Vertex tint: warm sand on the highs, cold shade in the hollows.
        let colors = vertex_colors(&positions, self.bed_seed);

        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_indices(Indices::U32(indices))
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    }
}

/// Per-vertex RGBA tint by height plus noise mottling: the bed reads
/// as sunlit sand on the ridges and cold shadow in the gullies.
fn vertex_colors(positions: &[[f32; 3]], seed: u32) -> Vec<[f32; 4]> {
    /// Bed floor and ridge-top heights for the colour ramp.
    const FLOOR_Y: f32 = -50.0;
    const CREST_Y: f32 = -15.0;
    /// Cold hollow shade and warm crest sand, linear RGB.
    const DEEP: [f32; 3] = [0.09, 0.13, 0.16];
    const CREST: [f32; 3] = [0.46, 0.40, 0.29];

    positions
        .iter()
        .map(|p| {
            let t = ((p[1] - FLOOR_Y) / (CREST_Y - FLOOR_Y)).clamp(0.0, 1.0);
            // Mottling keeps big faces from reading as one flat tone.
            let n = fbm(seed ^ 0x5eed, Vec3::from(*p) * 0.06, 2) * 0.5 + 0.5;
            let mottle = 0.8 + 0.4 * n;
            let mix = |a: f32, b: f32| (a + (b - a) * t) * mottle;
            [
                mix(DEEP[0], CREST[0]),
                mix(DEEP[1], CREST[1]),
                mix(DEEP[2], CREST[2]),
                1.0,
            ]
        })
        .collect()
}

/// Replace the mesh asset behind the terrain entity's handle.
fn swap_mesh(terrain: &Terrain, meshes: &mut Assets<Mesh>) {
    if let Some(mut mesh) = meshes.get_mut(&terrain.mesh) {
        *mesh = terrain.build_mesh();
    }
}

/// Shortest distance from p to a polyline.
fn distance_to_path(p: Vec3, points: &[Vec3]) -> f32 {
    points
        .windows(2)
        .map(|seg| distance_to_segment(p, seg[0], seg[1]))
        .fold(f32::MAX, f32::min)
}

/// Point-to-segment distance.
fn distance_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 < 1e-6 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare(carve: bool, chambers: Vec<Chamber>) -> Terrain {
        Terrain {
            bed_seed: 7,
            cave_seed: 1,
            carve_caves: carve,
            mounds: Vec::new(),
            chambers,
            tunnels: Vec::new(),
            mesh: Handle::default(),
        }
    }

    /// Rock reads negative below the bed, positive above it.
    #[test]
    fn bed_sign_convention() {
        let t = bare(false, Vec::new());
        let s = t.surface(0.0, 0.0);
        assert!(t.density(Vec3::new(0.0, s - 10.0, 0.0)) < 0.0);
        assert!(t.density(Vec3::new(0.0, s + 10.0, 0.0)) > 0.0);
    }

    /// A chamber carves its interior open; the same point is rock
    /// without the chamber.
    #[test]
    fn chamber_carves_cave() {
        let s = bare(false, Vec::new()).surface(3.0, -2.0);
        let centre = Vec3::new(3.0, s - 4.0, -2.0);
        let carved = bare(true, vec![Chamber {
            center: centre,
            radii: Vec3::splat(12.0),
        }]);
        assert!(carved.density(centre) > 0.0);
        assert!(bare(false, Vec::new()).density(centre) < 0.0);
    }

    /// The marching cubes pass emits triangles for the bed.
    #[test]
    fn mesh_has_triangles() {
        let mesh = bare(true, Vec::new()).build_mesh();
        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("no indices");
        };
        assert!(idx.len() >= 3);
    }
}