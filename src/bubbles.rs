//! Ambient bubbles: faint spheres rising from the bed and wrapping
//! at the surface. Pure dressing for the screensaver mood.

use bevy::prelude::*;
use rand::Rng;

use crate::sim::{SimSettings, TANK_HALF, sim_dt};

const BUBBLE_COUNT: usize = 40;
/// Rise speed band in world units per second.
const BUBBLE_RISE_MIN: f32 = 3.5;
const BUBBLE_RISE_MAX: f32 = 6.5;
/// Horizontal sway speed and amplitude.
const SWAY_SPEED: f32 = 2.0;
const SWAY_AMP: f32 = 1.5;

#[derive(Component)]
pub(crate) struct Bubble {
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
        // Pale translucent film.
        base_color: Color::srgba(0.75, 0.9, 1.0, 0.2),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..BUBBLE_COUNT {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(random_point(&mut rng))
                .with_scale(Vec3::splat(rng.random_range(0.6..1.4))),
            Bubble {
                phase: rng.random_range(0.0..std::f32::consts::TAU),
                speed: rng.random_range(BUBBLE_RISE_MIN..BUBBLE_RISE_MAX),
            },
        ));
    }
}

/// Bubbles rise, sway sideways, and respawn at the bed when they
/// reach the surface.
pub fn move_bubbles(
    mut q: Query<(&mut Transform, &Bubble)>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let dt = sim_dt(&time, &settings);
    let t = time.elapsed_secs();
    for (mut transform, bubble) in &mut q {
        transform.translation.y += bubble.speed * dt;
        transform.translation.x +=
            (t * SWAY_SPEED + bubble.phase).sin() * SWAY_AMP * dt;
        if transform.translation.y > TANK_HALF.y {
            transform.translation.y = -TANK_HALF.y;
        }
    }
}

fn random_point(rng: &mut impl Rng) -> Vec3 {
    Vec3::new(
        rng.random_range(-TANK_HALF.x..TANK_HALF.x) * 0.95,
        rng.random_range(-TANK_HALF.y..TANK_HALF.y),
        rng.random_range(-TANK_HALF.z..TANK_HALF.z) * 0.95,
    )
}