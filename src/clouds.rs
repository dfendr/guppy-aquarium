//! Soft translucent puff clusters scattered through the sky.

use bevy::prelude::*;
use rand::Rng;

use crate::sim::WORLD_RADIUS;

const CLUSTERS: usize = 36;
const PUFFS_PER_CLUSTER: std::ops::Range<usize> = 4..8;

pub fn spawn_clouds(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(Sphere::default());
    let material = materials.add(StandardMaterial {
        // High enough alpha to survive the dither quantization step.
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.4),
        alpha_mode: AlphaMode::Blend,
        ..default()
    });

    let mut rng = rand::rng();
    for _ in 0..CLUSTERS {
        let dir = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-0.3..0.5),
            rng.random_range(-1.0..1.0),
        );
        let center =
            dir.normalize_or_zero() * rng.random_range(0.3..0.9) * WORLD_RADIUS
                + Vec3::Y * rng.random_range(-20.0..60.0);

        for _ in 0..rng.random_range(PUFFS_PER_CLUSTER) {
            let offset = Vec3::new(
                rng.random_range(-34.0..34.0),
                rng.random_range(-5.0..5.0),
                rng.random_range(-22.0..22.0),
            );
            let scale = Vec3::new(
                rng.random_range(16.0..36.0),
                rng.random_range(4.0..7.0),
                rng.random_range(12.0..24.0),
            );
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform {
                    translation: center + offset,
                    scale,
                    ..default()
                },
            ));
        }
    }
}