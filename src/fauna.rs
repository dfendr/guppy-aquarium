//! Big slow fauna: manta rays gliding on lissajous paths and one whale
//! leviathan crossing the tank. The whale's scale against the fish is
//! the awe beat; fish flee it like a shark.

use bevy::prelude::*;
use rand::Rng;

use crate::meshes::triangle_soup;
use crate::sim::TANK_HALF;

/// Gliding mantas in the tank.
const MANTA_COUNT: usize = 3;
/// Manta wingspan scale in world units.
const MANTA_SCALE: f32 = 12.0;
/// Manta path rate, radians per second.
const MANTA_RATE: f32 = 0.07;
/// The leviathan: one, huge.
const WHALE_SCALE: f32 = 60.0;
/// Whale path rate; a crossing takes minutes, not seconds.
const WHALE_RATE: f32 = 0.018;
/// Path keeps fauna off the glass and the bed.
const PATH_MARGIN: Vec3 = Vec3::new(60.0, 25.0, 45.0);

#[derive(Component)]
pub struct Manta {
    phase: f32,
    flap: f32,
}

#[derive(Component)]
pub struct Whale {
    phase: f32,
}

pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let manta_mesh = triangle_soup(&mut meshes, &manta_triangles());
    let whale_mesh = triangle_soup(&mut meshes, &whale_triangles());
    let manta_mat = materials.add(StandardMaterial {
        // Grey-slate with a faint glow: a silhouette, not a hole.
        base_color: Color::srgb(0.16, 0.21, 0.3),
        emissive: Color::srgb(0.03, 0.05, 0.08).into(),
        double_sided: true,
        ..default()
    });
    let whale_mat = materials.add(StandardMaterial {
        // Unlit near-black: a pure silhouette the fog half-hides.
        base_color: Color::srgb(0.02, 0.045, 0.08),
        unlit: true,
        double_sided: true,
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..MANTA_COUNT {
        commands.spawn((
            Mesh3d(manta_mesh.clone()),
            MeshMaterial3d(manta_mat.clone()),
            Transform::from_scale(Vec3::splat(MANTA_SCALE)),
            Manta {
                phase: rng.random_range(0.0..core::f32::consts::TAU),
                flap: rng.random_range(0.8..1.4),
            },
        ));
    }
    commands.spawn((
        Mesh3d(whale_mesh),
        MeshMaterial3d(whale_mat),
        Transform::from_scale(Vec3::splat(WHALE_SCALE)),
        Whale {
            phase: rng.random_range(0.0..core::f32::consts::TAU),
        },
    ));
}

/// Lissajous cruise path inside the tank bounds.
fn path(t: f32, phase: f32, rate: f32, span: Vec3) -> Vec3 {
    let limit = TANK_HALF - PATH_MARGIN;
    Vec3::new(
        (t * rate + phase).sin() * limit.x * span.x,
        (t * rate * 0.6 + phase * 2.0).cos() * limit.y * span.y,
        (t * rate * 0.8 + phase * 3.0).sin() * limit.z * span.z,
    )
}

/// Mantas glide flat, banking into their turns with a slow flap roll.
pub fn move_mantas(
    mut q: Query<(&mut Transform, &Manta)>,
    time: Res<Time>,
) {
    let t = time.elapsed_secs();
    for (mut transform, manta) in &mut q {
        let pos = path(t, manta.phase, MANTA_RATE, Vec3::new(1.0, 0.5, 1.0));
        let ahead = path(t + 1.0, manta.phase, MANTA_RATE, Vec3::new(1.0, 0.5, 1.0));
        transform.translation = pos;
        orient(&mut transform, ahead - pos);
        // Bank roll sells the flap at orbit distance.
        let roll = (t * manta.flap + manta.phase).sin() * 0.35;
        transform.rotate_local_z(roll);
    }
}

/// The whale crosses slow and deep; orientation follows its path.
pub fn move_whales(
    mut q: Query<(&mut Transform, &Whale)>,
    time: Res<Time>,
) {
    let t = time.elapsed_secs();
    for (mut transform, whale) in &mut q {
        let pos = path(t, whale.phase, WHALE_RATE, Vec3::new(1.0, 0.35, 1.0));
        let ahead = path(t + 2.0, whale.phase, WHALE_RATE, Vec3::new(1.0, 0.35, 1.0));
        transform.translation = pos;
        orient(&mut transform, ahead - pos);
        // A deep slow roll, barely perceptible.
        transform.rotate_local_z((t * 0.1 + whale.phase).sin() * 0.1);
    }
}

/// Face the mesh +Z along `forward`; look_to aims -Z, so pass -forward.
fn orient(transform: &mut Transform, forward: Vec3) {
    transform.look_to(-forward, Vec3::Y);
}

/// Manta: flat diamond wings, cephalic horns, thin tail. Faces +Z.
fn manta_triangles() -> [[[f32; 3]; 3]; 7] {
    #[rustfmt::skip]
    let tris: [[[f32; 3]; 3]; 7] = [
        // Wing plane: nose horns to wing tips over a slight dome.
        [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 0.12, 0.1]],
        [[0.0, 0.0, 1.0], [0.0, 0.12, 0.1], [-1.0, 0.0, 0.0]],
        [[1.0, 0.0, 0.0], [0.0, 0.0, -0.6], [0.0, 0.12, 0.1]],
        [[-1.0, 0.0, 0.0], [0.0, 0.12, 0.1], [0.0, 0.0, -0.6]],
        // Tail.
        [[0.0, 0.0, -0.6], [0.04, 0.0, -1.5], [-0.04, 0.0, -1.5]],
        // Cephalic horns.
        [[0.0, 0.0, 1.0], [0.16, 0.0, 1.3], [0.06, 0.0, 0.9]],
        [[0.0, 0.0, 1.0], [-0.06, 0.0, 0.9], [-0.16, 0.0, 1.3]],
    ];
    tris
}

/// Whale: blunt head, heavy body, narrow peduncle, broad flukes.
fn whale_triangles() -> [[[f32; 3]; 3]; 12] {
    #[rustfmt::skip]
    let tris: [[[f32; 3]; 3]; 12] = [
        // Head cap into the mid-body diamond.
        [[0.0, 0.0, 1.1], [0.0, 0.3, 0.3], [0.32, 0.0, 0.3]],
        [[0.0, 0.0, 1.1], [0.32, 0.0, 0.3], [0.0, -0.26, 0.3]],
        [[0.0, 0.0, 1.1], [0.0, -0.26, 0.3], [-0.32, 0.0, 0.3]],
        [[0.0, 0.0, 1.1], [-0.32, 0.0, 0.3], [0.0, 0.3, 0.3]],
        // Mid diamond to the tail peduncle.
        [[0.0, 0.3, 0.3], [0.32, 0.0, 0.3], [0.0, 0.0, -0.8]],
        [[0.32, 0.0, 0.3], [0.0, -0.26, 0.3], [0.0, 0.0, -0.8]],
        [[0.0, -0.26, 0.3], [-0.32, 0.0, 0.3], [0.0, 0.0, -0.8]],
        [[-0.32, 0.0, 0.3], [0.0, 0.3, 0.3], [0.0, 0.0, -0.8]],
        // Flukes: broad swept tips.
        [[0.0, 0.0, -0.8], [0.55, 0.02, -1.25], [0.0, 0.0, -1.15]],
        [[0.0, 0.0, -0.8], [0.0, 0.0, -1.15], [-0.55, 0.02, -1.25]],
        // Dorsal fin.
        [[0.0, 0.28, -0.45], [0.0, 0.45, -0.75], [0.0, 0.2, -0.9]],
        // Pectoral fin.
        [[0.3, -0.05, 0.1], [0.62, -0.2, -0.25], [0.26, -0.08, -0.2]],
    ];
    tris
}