//! Feeding: right-click (or F, or South) drops a pellet at the cursor;
//! pellets sink and wobble; fish seek and eat them (see sim::flock).

use bevy::prelude::*;
use bevy_egui::EguiContexts;
use rand::Rng;

use crate::sim::{sim_dt, SimSettings, TANK_HALF};

const FOOD_SINK: f32 = 6.0;
const FOOD_WOBBLE: f32 = 3.0;
const FOOD_TTL_SECS: f32 = 20.0;
/// Bigger than a fish so the drop point reads at orbit range.
const FOOD_SCALE: f32 = 2.5;
/// Drop point just under the surface line.
const SURFACE_DROP: f32 = 5.0;

/// Wobble phase so pellets don't sway in lockstep; ttl counts down.
#[derive(Component)]
pub struct Food {
    pub phase: f32,
    pub ttl: f32,
}

#[derive(Resource)]
pub struct FoodAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

pub fn init(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    commands.insert_resource(FoodAssets {
        mesh: meshes.add(Sphere::default()),
        material: materials.add(StandardMaterial {
            // Warm glow so the drop point reads through the fog.
            base_color: Color::srgb(0.9, 0.62, 0.32),
            emissive: Color::srgb(0.5, 0.28, 0.1).into(),
            ..default()
        }),
    });
}

/// Right-click on the canvas (or F, or gamepad South) drops food where
/// the cursor ray meets the water surface.
pub fn drop_food(
    mut commands: Commands,
    mut contexts: EguiContexts,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    window: Single<&Window>,
    camera_q: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    assets: Res<FoodAssets>,
) {
    let egui_over = contexts
        .ctx_mut()
        .map(|ctx| ctx.egui_wants_pointer_input())
        .unwrap_or(false);
    let mut want = keys.just_pressed(KeyCode::KeyF);
    if mouse.just_pressed(MouseButton::Right) && !egui_over {
        want = true;
    }
    for gamepad in &gamepads {
        if gamepad.just_pressed(GamepadButton::South) {
            want = true;
        }
    }
    if !want {
        return;
    }

    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let (camera, transform) = *camera_q;
    let Ok(ray) = camera.viewport_to_world(transform, cursor) else {
        return;
    };

    // Drop where the ray meets the surface; upward rays fall back to a
    // point along the ray.
    let surface_y = TANK_HALF.y - SURFACE_DROP;
    let pos = if ray.direction.y < -1e-3 {
        let t = ((surface_y - ray.origin.y) / ray.direction.y).max(0.0);
        ray.origin + ray.direction * t
    } else {
        ray.origin + ray.direction * 150.0
    };
    let margin = Vec3::splat(SURFACE_DROP);
    let pos = pos.clamp(-TANK_HALF + margin, TANK_HALF - margin);

    let mut rng = rand::rng();
    commands.spawn((
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.material.clone()),
        Transform::from_translation(pos).with_scale(Vec3::splat(FOOD_SCALE)),
        Food {
            phase: rng.random_range(0.0..std::f32::consts::TAU),
            ttl: FOOD_TTL_SECS,
        },
    ));
}

/// Pellets sink, wobble, and expire.
pub fn move_food(
    mut commands: Commands,
    mut q: Query<(Entity, &mut Transform, &mut Food)>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let dt = sim_dt(&time, &settings);
    for (entity, mut transform, mut food) in &mut q {
        food.ttl -= time.delta_secs();
        if food.ttl <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        transform.translation.y -= FOOD_SINK * dt;
        transform.translation.x +=
            (time.elapsed_secs() + food.phase).sin() * FOOD_WOBBLE * dt;
        // Rest on the sand instead of sinking through it.
        transform.translation.y = transform.translation.y.max(-TANK_HALF.y + 2.0);
    }
}