//! Big slow fauna: manta rays steered boids-style toward slow lissajous
//! cruise targets, arcing around groves and each other.

use bevy::prelude::*;
use rand::Rng;

use crate::meshes::triangle_soup;
use crate::sim::{Obstacle, TANK_HALF};

/// Gliding mantas in the tank.
const MANTA_COUNT: usize = 3;
/// Manta wingspan scale in world units.
const MANTA_SCALE: f32 = 12.0;
/// Manta path rate, radians per second.
const MANTA_RATE: f32 = 0.07;
/// Path keeps fauna off the glass and the bed.
const PATH_MARGIN: Vec3 = Vec3::new(60.0, 25.0, 45.0);
/// Body clearance from obstacles: manta wingspan.
const MANTA_MARGIN: f32 = 14.0;
/// Manta-to-manta exclusion: body length plus margin.
const MANTA_AVOID: f32 = 36.0;
/// Cruise speed cap in world units per second.
const MANTA_SPEED: f32 = 6.0;
/// Goal pull toward the cruise target.
const MANTA_GOAL: f32 = 4.0;
/// Avoidance steer strength near contact.
const MANTA_AVOID_FORCE: f32 = 6.0;

#[derive(Component)]
pub struct Manta {
    phase: f32,
    flap: f32,
    /// Steering velocity; boids-style, capped at cruise speed.
    velocity: Vec3,
}

pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let manta_mesh = triangle_soup(&mut meshes, &manta_triangles());
    let manta_mat = materials.add(StandardMaterial {
        // Grey-slate with a faint glow: a silhouette, not a hole.
        base_color: Color::srgb(0.16, 0.21, 0.3),
        emissive: Color::srgb(0.03, 0.05, 0.08).into(),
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
                velocity: Vec3::ZERO,
            },
        ));
    }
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

/// Mantas steer like boids toward a slow lissajous cruise target:
/// goal pull on obstacle-cleaned targets, pairwise separation and
/// capped speed, so groves arc past instead of pinning them.
pub fn move_mantas(
    mut q: Query<(&mut Transform, &mut Manta)>,
    obstacles: Query<(&Transform, &Obstacle), Without<Manta>>,
    time: Res<Time>,
) {
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let columns = obstacle_columns(&obstacles);
    // Last frame's spots drive pairwise separation.
    let spots: Vec<Vec3> = q.iter().map(|(tr, _)| tr.translation).collect();

    for (i, (mut transform, mut manta)) in q.iter_mut().enumerate() {
        let pos = transform.translation;
        // Clean the cruise target off groves: mantas arc around them.
        let target =
            avoid_obstacles(path(t, manta.phase, MANTA_RATE, Vec3::new(1.0, 0.5, 1.0)), &columns, MANTA_MARGIN);
        let mut steer = (target - pos).normalize_or_zero() * MANTA_GOAL;

        // Separation and obstacle steer fade with closeness.
        for j in 0..spots.len() {
            if j == i {
                continue;
            }
            steer_away(&mut steer, pos, spots[j], MANTA_AVOID, MANTA_AVOID_FORCE);
        }
        for &(center, radius) in &columns {
            let delta = Vec3::new(pos.x - center.x, 0.0, pos.z - center.y);
            let dist = delta.length();
            let reach = radius + MANTA_MARGIN;
            if dist > 0.0 && dist < reach {
                steer += delta / dist * MANTA_AVOID_FORCE * (1.0 - dist / reach);
            }
        }

        manta.velocity += steer * dt;
        manta.velocity = manta.velocity.clamp_length_max(MANTA_SPEED);
        transform.translation += manta.velocity * dt;

        let forward = if manta.velocity.length_squared() > 1e-6 {
            manta.velocity
        } else {
            target - pos
        };
        orient(&mut transform, forward);
        // Bank roll sells the flap at orbit distance.
        let roll = (t * manta.flap + manta.phase).sin() * 0.35;
        transform.rotate_local_z(roll);
    }
}

/// Fade-weighted steer away from one spot inside `reach`.
fn steer_away(steer: &mut Vec3, pos: Vec3, spot: Vec3, reach: f32, force: f32) {
    let delta = pos - spot;
    let dist = delta.length();
    if dist > 0.0 && dist < reach {
        *steer += delta / dist * force * (1.0 - dist / reach);
    }
}

/// Flatten obstacles into (center_xz, radius) columns.
fn obstacle_columns(
    obstacles: &Query<(&Transform, &Obstacle), impl bevy::ecs::query::QueryFilter>,
) -> Vec<(Vec2, f32)> {
    obstacles
        .iter()
        .map(|(t, o)| (t.translation.xz(), o.0))
        .collect()
}

/// Push a cruise point out of obstacle columns.
fn avoid_obstacles(pos: Vec3, columns: &[(Vec2, f32)], margin: f32) -> Vec3 {
    let mut nudged = pos;
    for &(center, radius) in columns {
        let delta = Vec2::new(nudged.x, nudged.z) - center;
        let dist = delta.length();
        let reach = radius + margin;
        if dist > 0.0 && dist < reach {
            let push = delta / dist * (reach - dist);
            nudged.x += push.x;
            nudged.z += push.y;
        }
    }
    nudged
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