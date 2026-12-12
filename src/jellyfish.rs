//! Jellyfish: pulsing bells whose bioluminescence syncs through the
//! Kuramoto model -- coupled phase oscillators pull neighbours into
//! waves of light travelling across the swarm.

use bevy::prelude::*;
use rand::Rng;

use crate::sim::{SimSettings, TANK_HALF, sim_dt, wind_vector};

/// Default swarm size; the menu slider drives it live.
pub const JELLY_DEFAULT: usize = 26;
/// Bell radius in world units.
const BELL_SCALE: f32 = 5.0;
/// Pulse amplitude on the bell radius.
const PUMP: f32 = 0.25;
/// Kuramoto coupling strength, rad/s per radian of mismatch.
const COUPLING: f32 = 0.4;
/// Range within which jellyfish feel each other's phase.
const SYNC_RADIUS: f32 = 70.0;
/// Tentacle strands under each bell.
const TENTACLES: usize = 5;
/// Extra padding around each obstacle for jellies.
const JELLY_MARGIN: f32 = 8.0;
/// Strength of the obstacle repulsion push.
const OBSTACLE_PUSH: f32 = 1.5;
/// Bell hues: violet, teal, rose, blue.
const HUES: [f32; 4] = [288.0, 178.0, 348.0, 210.0];

#[derive(Component)]
pub(crate) struct Jelly {
    phase: f32,
    omega: f32,
    hue: f32,
    bell: Handle<StandardMaterial>,
    drift: Vec3,
}

/// Spawns one jellyfish: pulsing bell plus hanging tentacle strands.
/// Mesh handles are shared; only the hue-tinted material is per jelly.
fn spawn_one(
    commands: &mut Commands,
    bell_mesh: Handle<Mesh>,
    tentacle_mesh: Handle<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mut rng = rand::rng();
    let hue = HUES[rng.random_range(0..HUES.len())];
    let bell_mat = materials.add(StandardMaterial {
        base_color: Color::hsva(hue, 0.5, 0.8, 0.3),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        emissive: Color::hsv(hue, 0.7, 0.2).into(),
        ..default()
    });

    let pos = Vec3::new(
        rng.random_range(-TANK_HALF.x * 0.9..TANK_HALF.x * 0.9),
        rng.random_range(-TANK_HALF.y * 0.7..TANK_HALF.y * 0.8),
        rng.random_range(-TANK_HALF.z * 0.9..TANK_HALF.z * 0.9),
    );
    let bell = commands
        .spawn((
            Mesh3d(bell_mesh),
            MeshMaterial3d(bell_mat.clone()),
            Transform::from_translation(pos).with_scale(Vec3::splat(BELL_SCALE)),
            Jelly {
                phase: rng.random_range(0.0..core::f32::consts::TAU),
                omega: rng.random_range(1.2..2.0),
                hue,
                bell: bell_mat.clone(),
                drift: Vec3::new(
                    rng.random_range(-1.0..1.0),
                    0.0,
                    rng.random_range(-1.0..1.0),
                ),
            },
        ))
        .id();

    for i in 0..TENTACLES {
        // Ring under the rim, in parent units; the bell scale carries them.
        let angle = i as f32 / TENTACLES as f32 * core::f32::consts::TAU;
        let len = rng.random_range(0.7..1.1);
        commands.entity(bell).with_child((
            Mesh3d(tentacle_mesh.clone()),
            MeshMaterial3d(bell_mat.clone()),
            Transform {
                translation: Vec3::new(angle.cos() * 0.3, -0.4 - len * 0.5, angle.sin() * 0.3),
                scale: Vec3::new(0.07, len, 0.07),
                ..default()
            },
        ));
    }
}

/// Keeps the swarm at the menu's count.
pub fn sync_jellies(
    mut commands: Commands,
    jellies: Query<Entity, With<Jelly>>,
    settings: Res<SimSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cached: Local<Option<(Handle<Mesh>, Handle<Mesh>)>>,
) {
    let current = jellies.iter().count();
    if current < settings.jelly_count {
        // Shared meshes: one allocation serves the whole swarm.
        if cached.is_none() {
            *cached = Some((
                meshes.add(Sphere::default()),
                meshes.add(Cylinder::default()),
            ));
        }
        let (bell_mesh, tentacle_mesh) = cached.clone().unwrap();
        for _ in current..settings.jelly_count {
            spawn_one(
                &mut commands,
                bell_mesh.clone(),
                tentacle_mesh.clone(),
                &mut materials,
            );
        }
    } else if current > settings.jelly_count {
        let mut removable: Vec<Entity> = jellies.iter().collect();
        removable.reverse();
        for entity in removable.into_iter().take(current - settings.jelly_count) {
            commands.entity(entity).despawn();
        }
    }
}

/// Kuramoto phase coupling, bell pump, glow pulse and slow drift.
pub fn pulse_jellies(
    mut q: Query<(Entity, &mut Transform, &mut Jelly)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    obstacles: Query<(&Transform, &crate::sim::Obstacle), Without<Jelly>>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    // Snapshot positions and phases for neighbour coupling.
    let snapshot: Vec<(Entity, Vec3, f32)> = q
        .iter()
        .map(|(e, t, j)| (e, t.translation, j.phase))
        .collect();

    let dt = sim_dt(&time, &settings);
    let current = wind_vector(&settings) * 0.25;

    for (entity, mut transform, mut jelly) in &mut q {
        // Kuramoto: dphase = omega + K * sum(sin(phase_j - phase_i)).
        let mut pull = 0.0;
        let mut neighbours = 0;
        for &(other, pos, other_phase) in &snapshot {
            if other == entity {
                continue;
            }
            if (pos - transform.translation).length() > SYNC_RADIUS {
                continue;
            }
            pull += (other_phase - jelly.phase).sin();
            neighbours += 1;
        }
        if neighbours > 0 {
            jelly.phase += (jelly.omega + COUPLING * pull / neighbours as f32) * dt;
        } else {
            jelly.phase += jelly.omega * dt;
        }
        jelly.phase %= core::f32::consts::TAU;

        // Bell contracts as the phase sine peaks; thrust follows.
        let pump = jelly.phase.sin();
        let scale = BELL_SCALE * (1.0 + PUMP * pump);
        transform.scale = Vec3::new(scale, scale * (1.0 - 0.4 * PUMP * pump), scale);
        // Contraction pushes water down and the bell up.
        transform.translation.y -= pump * jelly.omega * 1.2 * dt;
        transform.translation += (current + jelly.drift * 0.6) * dt;

        // Obstacle repulsion: same columns fish steer around.
        let flat = Vec2::new(transform.translation.x, transform.translation.z);
        for (obstacle_transform, obstacle) in &obstacles {
            let delta = flat - obstacle_transform.translation.xz();
            let dist = delta.length();
            let reach = obstacle.0 + JELLY_MARGIN;
            if dist > 0.0 && dist < reach {
                let push = delta / dist * (reach - dist) * OBSTACLE_PUSH;
                transform.translation.x += push.x * dt;
                transform.translation.z += push.y * dt;
            }
        }

        // Wrap at the glass like the motes.
        transform.translation = crate::sim::wrap_to_tank(transform.translation);

        // Glow pulse: emissive rides the same oscillator.
        let glow = ((pump + 1.0) * 0.5).powf(3.0);
        if let Some(mut mat) = materials.get_mut(&jelly.bell) {
            mat.emissive = Color::hsv(jelly.hue, 0.75, 0.08 + 0.55 * glow).into();
        }
    }
}