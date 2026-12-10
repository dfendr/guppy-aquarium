//! Drifting motes: faint specks carried by the water current so its
//! strength and direction read on screen.

use bevy::prelude::*;
use rand::Rng;

use crate::sim::{SimSettings, TANK_HALF, sim_dt, wind_vector};

const MOTE_COUNT: usize = 150;
/// Mote drift per unit of current strength.
const DRIFT_PER_STRENGTH: f32 = 3.0;
/// Slow marine-snow sink.
const SINK: f32 = 1.2;
/// Turbulence wobble per axis.
const TURBULENCE: f32 = 0.4;

#[derive(Component)]
pub(crate) struct Mote {
    speed: f32,
    phase: f32,
}

pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(Sphere::default());
    let material = materials.add(StandardMaterial {
        // Pale speck; unlit so it reads inside the fog.
        base_color: Color::srgba(0.7, 0.85, 0.9, 0.16),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..MOTE_COUNT {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(random_point(&mut rng))
                .with_scale(Vec3::splat(rng.random_range(0.3..0.7))),
            Mote {
                speed: rng.random_range(0.7..1.3),
                phase: rng.random_range(0.0..std::f32::consts::TAU),
            },
        ));
    }
}

/// Motes ride the current, sink slowly, and wrap at the glass.
pub fn move_motes(
    mut q: Query<(&mut Transform, &Mote)>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let dt = sim_dt(&time, &settings);
    let drift = wind_vector(&settings) * DRIFT_PER_STRENGTH;
    let t = time.elapsed_secs();
    for (mut transform, mote) in &mut q {
        let wobble = Vec3::new(
            (t + mote.phase).sin() * TURBULENCE,
            -SINK,
            (t * 0.7 + mote.phase).cos() * TURBULENCE,
        );
        transform.translation += (drift * mote.speed + wobble) * dt;
        wrap(&mut transform.translation);
    }
}

/// Fold each axis back into the tank so motes re-enter downstream.
fn wrap(pos: &mut Vec3) {
    pos.x = wrap_axis(pos.x, TANK_HALF.x);
    pos.y = wrap_axis(pos.y, TANK_HALF.y);
    pos.z = wrap_axis(pos.z, TANK_HALF.z);
}

fn wrap_axis(value: f32, half: f32) -> f32 {
    (value + half).rem_euclid(half * 2.0) - half
}

fn random_point(rng: &mut impl Rng) -> Vec3 {
    Vec3::new(
        rng.random_range(-TANK_HALF.x..TANK_HALF.x),
        rng.random_range(-TANK_HALF.y..TANK_HALF.y),
        rng.random_range(-TANK_HALF.z..TANK_HALF.z),
    )
}