//! Generative cloud field: seeded puff clusters that drift on the wind and
//! wrap around the camera, so the sky never runs out.

use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::Rng;
use rand::SeedableRng;

use crate::sim::{sim_dt, wind_vector, SimSettings};

/// Wrap box side length; clusters recycle around the camera beyond this.
const SPAN: f32 = 1600.0;
const PUFFS_PER_CLUSTER: std::ops::Range<usize> = 6..10;
const CLOUD_ALPHA: f32 = 0.4;

#[derive(Component)]
pub struct CloudAnchor(Vec3);

#[derive(Resource)]
pub struct CloudField {
    /// None until the first field build; a real seed can be any u32.
    seed: Option<u32>,
}

#[derive(Resource)]
pub struct CloudAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

/// Creates the shared cloud assets and the field marker. Called from setup;
/// the sentinel seed makes the first Update frame build the field.
pub fn init(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    commands.insert_resource(CloudAssets {
        mesh: meshes.add(Sphere::default()),
        material: materials.add(StandardMaterial {
            // High enough alpha to survive the dither quantization step.
            base_color: Color::srgba(1.0, 1.0, 1.0, CLOUD_ALPHA),
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
    });
    commands.insert_resource(CloudField { seed: None });
}

/// (Re)builds the field when the menu seed changes; no-op otherwise.
pub fn sync_cloud_field(
    mut commands: Commands,
    assets: Res<CloudAssets>,
    mut field: ResMut<CloudField>,
    clusters: Query<Entity, With<CloudAnchor>>,
    settings: Res<SimSettings>,
) {
    if field.seed == Some(settings.cloud_seed) {
        return;
    }

    for entity in &clusters {
        commands.entity(entity).despawn();
    }

    let mut rng = StdRng::seed_from_u64(settings.cloud_seed as u64);
    let cluster_count = rng.random_range(110..150);
    for _ in 0..cluster_count {
        let anchor = cluster_center(&mut rng);
        let cluster = commands
            .spawn((
                CloudAnchor(anchor),
                // Puffs inherit visibility; Visibility brings the chain.
                Visibility::default(),
                Transform::from_translation(anchor),
            ))
            .id();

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
                Mesh3d(assets.mesh.clone()),
                MeshMaterial3d(assets.material.clone()),
                ChildOf(cluster),
                Transform {
                    translation: offset,
                    scale,
                    ..default()
                },
            ));
        }
    }

    field.seed = Some(settings.cloud_seed);
}

/// Wind drift plus the wrap that makes the field feel endless.
pub fn drift_clouds(
    mut clusters: Query<(&mut CloudAnchor, &mut Transform), With<CloudAnchor>>,
    // Without keeps the transform access disjoint from the cloud query.
    camera: Single<&Transform, (With<Camera3d>, Without<CloudAnchor>)>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let wind = wind_vector(&settings);
    let dt = sim_dt(&time, &settings);

    for (mut anchor, mut transform) in &mut clusters {
        anchor.0 += wind * dt;
        transform.translation = wrap_around(anchor.0, camera.translation);
    }
}

fn cluster_center(rng: &mut StdRng) -> Vec3 {
    Vec3::new(
        rng.random_range(-SPAN / 2.0..SPAN / 2.0),
        rng.random_range(-60.0..140.0),
        rng.random_range(-SPAN / 2.0..SPAN / 2.0),
    )
}

/// Keeps the anchor inside the wrap box centered on the observer.
fn wrap_around(anchor: Vec3, observer: Vec3) -> Vec3 {
    let mut rel = anchor - observer;
    rel.x = wrap_axis(rel.x);
    rel.z = wrap_axis(rel.z);
    observer + rel
}

fn wrap_axis(offset: f32) -> f32 {
    let half = SPAN / 2.0;
    (offset + half).rem_euclid(SPAN) - half
}