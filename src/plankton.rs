//! Plankton: dense krill clouds. Each swarm rides a wandering anchor
//! (a slow lissajous point); individuals hold near their anchor with
//! turbulence and scatter when a shark closes in. Sheer count is the
//! point: hundreds of specks read as living clouds.

use bevy::prelude::*;
use rand::Rng;

use crate::sim::{SimSettings, TANK_HALF, sim_dt, wind_vector};

/// Default cloud speck count; the menu slider drives it live.
pub const KRILL_DEFAULT: usize = 700;
/// Wanderer anchors the clouds gather around.
const ANCHORS: usize = 4;
/// Anchor lissajous rates.
const ANCHOR_SPEED: f32 = 0.05;
/// Hold spring toward the anchor.
const HOLD: f32 = 0.9;
/// Turbulence wobble per axis.
const TURBULENCE: f32 = 2.2;
/// Scatter burst radius around a shark.
const FLEE_RADIUS: f32 = 45.0;
/// Scatter push strength.
const FLEE_FORCE: f32 = 30.0;

#[derive(Component)]
pub(crate) struct Krill {
    anchor: usize,
    phase: f32,
    speed: f32,
}

pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(Sphere::default());
    let material = materials.add(StandardMaterial {
        // Pale biotic speck; additive so clouds glow against the dark.
        base_color: Color::srgba(0.45, 0.8, 0.85, 0.3),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        ..default()
    });
    commands.insert_resource(PlanktonAssets {
        mesh,
        material,
    });
}

#[derive(Resource)]
pub(crate) struct PlanktonAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

/// Keeps the cloud count at the menu's slider.
pub fn sync_krill(
    mut commands: Commands,
    krill: Query<Entity, With<Krill>>,
    settings: Res<SimSettings>,
    assets: Res<PlanktonAssets>,
) {
    let current = krill.iter().count();
    if current < settings.krill_count {
        let mut rng = rand::rng();
        for _ in current..settings.krill_count {
            commands.spawn((
                Mesh3d(assets.mesh.clone()),
                MeshMaterial3d(assets.material.clone()),
                Transform::from_translation(random_point(&mut rng))
                    .with_scale(Vec3::splat(rng.random_range(0.25..0.5))),
                Krill {
                    anchor: rng.random_range(0..ANCHORS),
                    phase: rng.random_range(0.0..core::f32::consts::TAU),
                    speed: rng.random_range(0.7..1.3),
                },
            ));
        }
    } else if current > settings.krill_count {
        let mut removable: Vec<Entity> = krill.iter().collect();
        removable.reverse();
        for entity in removable.into_iter().take(current - settings.krill_count) {
            commands.entity(entity).despawn();
        }
    }
}

/// Anchors wander on lissajous paths; krill hold near theirs, wobble,
/// ride the current, and bolt from sharks.
pub fn move_krill(
    mut q: Query<(&mut Transform, &Krill)>,
    sharks: Query<&Transform, (With<crate::sim::Shark>, Without<Krill>)>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let t = time.elapsed_secs();
    // Wander each anchor on its own slow lissajous.
    let mut points = [Vec3::ZERO; ANCHORS];
    for (i, p) in points.iter_mut().enumerate() {
        let f = ANCHOR_SPEED * (i as f32 + 1.7);
        *p = Vec3::new(
            (t * f + i as f32).sin() * TANK_HALF.x * 0.75,
            (t * f * 0.7 + i as f32 * 2.0).cos() * TANK_HALF.y * 0.6,
            (t * f * 0.85 + i as f32 * 4.0).sin() * TANK_HALF.z * 0.75,
        );
    }

    let dt = sim_dt(&time, &settings);
    let drift = wind_vector(&settings) * 1.5;
    let shark_pos: Vec<Vec3> = sharks.iter().map(|t| t.translation).collect();

    for (mut transform, krill) in &mut q {
        let hold = points[krill.anchor] - transform.translation;
        let wobble = Vec3::new(
            (t * 1.3 + krill.phase).sin(),
            (t * 1.7 + krill.phase * 2.0).cos(),
            (t * 1.1 + krill.phase * 3.0).sin(),
        );
        let mut vel = hold * HOLD + wobble * TURBULENCE + drift;

        // Sharks scatter the clouds.
        for &sp in &shark_pos {
            let away = transform.translation - sp;
            let dist = away.length();
            if dist > 0.0 && dist < FLEE_RADIUS {
                vel += away.normalize() * FLEE_FORCE * (1.0 - dist / FLEE_RADIUS);
            }
        }

        transform.translation += vel * krill.speed * dt;
        // Wrap at the glass so clouds re-enter upstream.
        transform.translation = crate::sim::wrap_to_tank(transform.translation);
    }
}

fn random_point(rng: &mut impl Rng) -> Vec3 {
    Vec3::new(
        rng.random_range(-TANK_HALF.x..TANK_HALF.x),
        rng.random_range(-TANK_HALF.y..TANK_HALF.y),
        rng.random_range(-TANK_HALF.z..TANK_HALF.z),
    )
}