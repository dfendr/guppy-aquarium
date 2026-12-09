//! Aquarium sim: fish boids in a tank, orbit camera, shark hunters.

use bevy::ecs::message::MessageReader;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use rand::Rng;

use crate::dither::DitherSettings;
use crate::food;

/// Tank interior half-extents; fish turn before the glass.
pub const TANK_HALF: Vec3 = Vec3::new(220.0, 90.0, 140.0);
const WALL_MARGIN: f32 = 25.0;
const WALL_FORCE: f32 = 8.0;

const SEPARATION_RADIUS: f32 = 7.0;
const FLEE_RADIUS: f32 = 45.0;
const FLEE_FORCE: f32 = 2.5;

/// Food lure tuning.
const FEED_SENSE: f32 = 150.0;
const FEED_PULL: f32 = 2.5;
const EAT_RADIUS: f32 = 6.0;

const SHARK_COUNT: usize = 2;
const SHARK_SCALE: f32 = 2.5;
const SHARK_SPEED: f32 = 1.15;
const SHARK_STEER: f32 = 2.0;

const ORBIT_PITCH_LIMIT: f32 = 1.35;
const ORBIT_ZOOM_MIN: f32 = 80.0;
const ORBIT_ZOOM_MAX: f32 = 900.0;
const ZOOM_STEP: f32 = 30.0;
/// Trigger zoom rate in world units per second.
const ZOOM_RATE: f32 = 240.0;
const MOUSE_SENSITIVITY: f32 = 0.0022;
const STICK_SENSITIVITY: f32 = 2.4;
const DEADZONE: f32 = 0.15;

/// Water current nudge on the flock; wind sliders drive it.
const CURRENT_PUSH: f32 = 0.4;

/// Scaled sim step; the menu's time_scale drives slow motion.
pub fn sim_dt(time: &Time, settings: &SimSettings) -> f32 {
    time.delta_secs() * settings.time_scale
}

/// Horizontal current from the menu's direction (degrees) and strength.
pub fn wind_vector(settings: &SimSettings) -> Vec3 {
    let yaw = settings.wind_yaw.to_radians();
    Vec3::new(yaw.cos(), 0.0, yaw.sin()) * settings.wind_strength
}

#[derive(Resource)]
pub struct SimSettings {
    pub flock_size: usize,
    pub max_speed: f32,
    pub min_speed: f32,
    pub perception: f32,
    pub separation: f32,
    pub alignment: f32,
    pub cohesion: f32,
    pub time_scale: f32,
    pub wind_strength: f32,
    pub wind_yaw: f32,
}

impl Default for SimSettings {
    fn default() -> Self {
        Self {
            flock_size: 300,
            max_speed: 26.0,
            min_speed: 10.0,
            perception: 16.0,
            separation: 1.6,
            alignment: 1.0,
            cohesion: 0.8,
            time_scale: 1.0,
            wind_strength: 4.0,
            wind_yaw: 35.0,
        }
    }
}

#[derive(Component)]
pub struct Velocity(pub Vec3);

/// AI hunter: chases the nearest fish, fish flee it.
#[derive(Component)]
pub struct Shark;

#[derive(Resource)]
pub struct BirdAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
    pub shark_material: Handle<StandardMaterial>,
}

/// Orbit cam tuning; exposed as dev-menu sliders.
#[derive(Resource)]
pub struct CameraRig {
    pub distance: f32,
    pub stiffness: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            distance: 380.0,
            stiffness: 8.0,
        }
    }
}

/// Orbit bounds, shared with the dev menu so they cannot drift.
pub const ZOOM_RANGE: std::ops::RangeInclusive<f32> = ORBIT_ZOOM_MIN..=ORBIT_ZOOM_MAX;

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(SimSettings::default());
    commands.insert_resource(CameraRig::default());
    food::init(&mut commands, &mut meshes, &mut materials);

    let mesh = meshes.add(Cone::default());
    let material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.93, 0.93, 0.96),
        ..default()
    });
    let shark_material = materials.add(StandardMaterial {
        // Dark slate reads as "hunter" under the dither ramp.
        base_color: Color::srgb(0.18, 0.22, 0.27),
        ..default()
    });
    commands.insert_resource(BirdAssets {
        mesh: mesh.clone(),
        material: material.clone(),
        shark_material,
    });

    commands.spawn((
        Camera3d::default(),
        Camera {
            // Deep water teal; the dither pass restyles it.
            clear_color: Color::srgb(0.12, 0.34, 0.44).into(),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            far: 3000.0,
            ..default()
        }),
        // Underwater depth cue.
        DistanceFog {
            color: Color::srgb(0.12, 0.34, 0.44),
            falloff: FogFalloff::Linear {
                start: 200.0,
                end: 1100.0,
            },
            ..default()
        },
        DitherSettings::default(),
        // Matches the yaw=0 orbit pose: no first-frame lerp jump.
        Transform::from_xyz(0.0, 0.0, 380.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Glass shell: double-sided blend box around the tank.
    let glass_mesh = meshes.add(Cuboid::default());
    let glass_material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.55, 0.78, 0.88, 0.06),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(glass_mesh.clone()),
        MeshMaterial3d(glass_material),
        Transform {
            scale: TANK_HALF * 2.0,
            ..default()
        },
    ));

    // Sand bed under the tank.
    let floor_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.72, 0.66, 0.5),
        ..default()
    });
    commands.spawn((
        Mesh3d(glass_mesh),
        MeshMaterial3d(floor_material),
        Transform {
            translation: Vec3::new(0.0, -TANK_HALF.y - 3.0, 0.0),
            scale: Vec3::new(TANK_HALF.x * 2.0 + 120.0, 6.0, TANK_HALF.z * 2.0 + 120.0),
            ..default()
        },
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: 2_500.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.0, 0.5, 0.0)),
    ));

    commands.spawn(AmbientLight {
        color: Color::srgb(0.55, 0.7, 0.85),
        brightness: 0.35,
        ..default()
    });
}

/// Reconcile live fish count with the menu slider.
pub fn sync_flock_size(
    mut commands: Commands,
    fish: Query<Entity, (With<Velocity>, Without<Shark>)>,
    settings: Res<SimSettings>,
    assets: Res<BirdAssets>,
) {
    let current = fish.iter().count();
    let target = settings.flock_size;

    if current < target {
        for _ in current..target {
            commands.spawn((
                Mesh3d(assets.mesh.clone()),
                MeshMaterial3d(assets.material.clone()),
                Transform::from_translation(random_position()),
                Velocity(random_velocity(settings.max_speed)),
            ));
        }
    } else if current > target {
        let mut removable: Vec<Entity> = fish.iter().collect();
        removable.reverse();
        for entity in removable.into_iter().take(current - target) {
            commands.entity(entity).despawn();
        }
    }
}

/// Left-drag (or right stick) orbits; wheel (or triggers) zoom.
pub fn orbit_camera(
    mut contexts: EguiContexts,
    mut mouse_motion: MessageReader<MouseMotion>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    gamepads: Query<&Gamepad>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut rig: ResMut<CameraRig>,
    settings: Res<SimSettings>,
    time: Res<Time>,
    mut yaw: Local<f32>,
    mut pitch: Local<f32>,
) {
    let egui_over = contexts
        .ctx_mut()
        .map(|ctx| ctx.egui_wants_pointer_input())
        .unwrap_or(false);
    let dragging = mouse.pressed(MouseButton::Left) && !egui_over;

    for ev in mouse_motion.read() {
        if !dragging {
            continue;
        }
        *yaw -= ev.delta.x * MOUSE_SENSITIVITY;
        *pitch -= ev.delta.y * MOUSE_SENSITIVITY;
    }

    for ev in wheel.read() {
        rig.distance -= ev.y * ZOOM_STEP;
    }

    let dt = time.delta_secs();
    for gamepad in &gamepads {
        let rx = gamepad.get(GamepadAxis::RightStickX).unwrap_or(0.0);
        let ry = gamepad.get(GamepadAxis::RightStickY).unwrap_or(0.0);
        if rx.abs() > DEADZONE {
            *yaw -= rx * STICK_SENSITIVITY * dt;
        }
        if ry.abs() > DEADZONE {
            *pitch -= ry * STICK_SENSITIVITY * dt;
        }
        if let Some(trigger) = gamepad.get(GamepadButton::RightTrigger2) {
            rig.distance += trigger * ZOOM_RATE * dt;
        }
        if let Some(trigger) = gamepad.get(GamepadButton::LeftTrigger2) {
            rig.distance -= trigger * ZOOM_RATE * dt;
        }
    }
    rig.distance = rig.distance.clamp(ORBIT_ZOOM_MIN, ORBIT_ZOOM_MAX);

    *pitch = pitch.clamp(-ORBIT_PITCH_LIMIT, ORBIT_PITCH_LIMIT);

    // yaw=0 sits on +Z, matching the spawn pose.
    let offset = Vec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ) * rig.distance;

    let dt = sim_dt(&time, &settings);
    let t = (rig.stiffness * dt).min(1.0);
    camera.translation = camera.translation.lerp(offset, t);
    camera.rotation = Transform::from_translation(camera.translation)
        .looking_at(Vec3::ZERO, Vec3::Y)
        .rotation;
}

/// Classic separation / alignment / cohesion plus wall avoidance,
/// shark flee, and food seeking.
pub fn flock(
    mut commands: Commands,
    mut q: Query<(Entity, &mut Velocity, &Transform, Option<&Shark>)>,
    pellets: Query<(Entity, &Transform), With<food::Food>>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    // Snapshot everyone so fish can react without conflicting borrows.
    // Sharks are tracked separately as flee threats.
    let mut snapshot: Vec<(Entity, Vec3, Vec3)> = Vec::new();
    let mut sharks: Vec<Vec3> = Vec::new();
    for (entity, velocity, transform, maybe_shark) in q.iter() {
        if maybe_shark.is_some() {
            sharks.push(transform.translation);
            continue;
        }
        snapshot.push((entity, transform.translation, velocity.0));
    }
    let pellets: Vec<(Entity, Vec3)> = pellets
        .iter()
        .map(|(e, t)| (e, t.translation))
        .collect();

    let dt = sim_dt(&time, &settings);
    let current = wind_vector(&settings);
    let max_force = settings.max_speed * 2.5;

    for (entity, mut velocity, transform, maybe_shark) in &mut q {
        if maybe_shark.is_some() {
            // Sharks are steered by shark_ai, not by the flock.
            continue;
        }
        let pos = transform.translation;
        let mut center = Vec3::ZERO;
        let mut avg_velocity = Vec3::ZERO;
        let mut separation = Vec3::ZERO;
        let mut neighbors = 0;

        for &(other, other_pos, other_velocity) in &snapshot {
            if other == entity {
                continue;
            }
            let delta = pos - other_pos;
            let dist = delta.length();
            if dist == 0.0 || dist > settings.perception {
                continue;
            }
            neighbors += 1;
            center += other_pos;
            avg_velocity += other_velocity;
            if dist < SEPARATION_RADIUS {
                separation += delta / (dist * dist);
            }
        }

        let mut steer = Vec3::ZERO;
        if neighbors > 0 {
            let center = center / neighbors as f32;
            let avg_velocity = avg_velocity / neighbors as f32;

            let desired = (center - pos).normalize_or_zero() * settings.max_speed;
            steer += (desired - velocity.0).clamp_length_max(max_force) * settings.cohesion;

            let desired = avg_velocity.normalize_or_zero() * settings.max_speed;
            steer += (desired - velocity.0).clamp_length_max(max_force) * settings.alignment;
        }
        if separation.length_squared() > 0.0 {
            let desired = separation.normalize() * settings.max_speed;
            steer += (desired - velocity.0).clamp_length_max(max_force) * settings.separation;
        }

        // Current nudges the flock downstream.
        steer += current * CURRENT_PUSH;

        // Wall avoidance: push back inside the margin band.
        let over = (pos.abs() - (TANK_HALF - WALL_MARGIN)).max(Vec3::ZERO);
        if over.length_squared() > 0.0 {
            steer -= over * pos.signum() * WALL_FORCE;
        }

        // Sharks scatter nearby fish.
        for &shark_pos in &sharks {
            let away = pos - shark_pos;
            let dist = away.length();
            if dist > 0.0 && dist < FLEE_RADIUS {
                let urgency = 1.0 - dist / FLEE_RADIUS;
                steer += away.normalize() * settings.max_speed * FLEE_FORCE * urgency;
            }
        }

        // Food lure: the nearest pellet within sense beats school drift.
        let mut best: Option<(f32, Entity, Vec3)> = None;
        for &(pellet, pellet_pos) in &pellets {
            let d = (pellet_pos - pos).length();
            if d < FEED_SENSE && best.map_or(true, |(bd, _, _)| d < bd) {
                best = Some((d, pellet, pellet_pos));
            }
        }
        if let Some((d, pellet, pellet_pos)) = best {
            if d < EAT_RADIUS {
                commands.entity(pellet).despawn();
            } else {
                let desired = (pellet_pos - pos).normalize_or_zero() * settings.max_speed;
                steer += (desired - velocity.0).clamp_length_max(max_force) * FEED_PULL;
            }
        }

        velocity.0 += steer * dt;
        if velocity.0.length_squared() < 1e-4 {
            velocity.0 = Vec3::Z * settings.min_speed;
        }
        velocity.0 = velocity
            .0
            .clamp_length_min(settings.min_speed)
            .clamp_length_max(settings.max_speed);
    }
}

pub fn move_birds(
    mut q: Query<(&mut Transform, &Velocity)>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let dt = sim_dt(&time, &settings);
    for (mut transform, velocity) in &mut q {
        transform.translation += velocity.0 * dt;
        // Hard clamp at the glass; the wall force does the steering.
        transform.translation = transform.translation.clamp(-TANK_HALF, TANK_HALF);
        if velocity.0.length_squared() > 1e-6 {
            // Basis from velocity: no roll, cone tip follows travel.
            let forward = velocity.0.normalize();
            let right = Vec3::Y.cross(forward);
            let right = if right.length_squared() < 1e-6 {
                Vec3::X
            } else {
                right.normalize()
            };
            let up = forward.cross(right);
            // Cone primitive points +Y; map it onto +Z before orienting.
            transform.rotation = Quat::from_mat3(&Mat3::from_cols(right, up, forward))
                * Quat::from_rotation_x(core::f32::consts::FRAC_PI_2);
        }
    }
}

/// Keeps SHARK_COUNT hunters in the tank.
pub fn sync_sharks(
    mut commands: Commands,
    sharks: Query<Entity, With<Shark>>,
    settings: Res<SimSettings>,
    assets: Res<BirdAssets>,
) {
    let current = sharks.iter().count();
    if current >= SHARK_COUNT {
        return;
    }
    for _ in current..SHARK_COUNT {
        commands.spawn((
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.shark_material.clone()),
            Transform::from_translation(random_position())
                .with_scale(Vec3::splat(SHARK_SCALE)),
            Velocity(random_velocity(settings.max_speed)),
            Shark,
        ));
    }
}

/// Hunters chase the nearest fish at slightly above flock speed.
pub fn shark_ai(
    mut q: Query<(&mut Velocity, &Transform), With<Shark>>,
    fish: Query<&Transform, (With<Velocity>, Without<Shark>)>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let dt = sim_dt(&time, &settings);
    for (mut velocity, transform) in &mut q {
        // Nearest fish is the hunt target.
        let mut target = None;
        let mut best = f32::MAX;
        for t in &fish {
            let d = (t.translation - transform.translation).length();
            if d < best {
                best = d;
                target = Some(t.translation);
            }
        }
        let Some(target) = target else {
            continue;
        };

        let max_speed = settings.max_speed * SHARK_SPEED;
        let desired = (target - transform.translation).normalize_or_zero() * max_speed;
        let k = (SHARK_STEER * dt).min(1.0);
        velocity.0 = velocity.0.lerp(desired, k);
        velocity.0 = velocity
            .0
            .clamp_length_min(settings.min_speed)
            .clamp_length_max(max_speed);
    }
}

fn random_position() -> Vec3 {
    let mut rng = rand::rng();
    Vec3::new(
        rng.random_range(-TANK_HALF.x..TANK_HALF.x) * 0.8,
        rng.random_range(-TANK_HALF.y..TANK_HALF.y) * 0.8,
        rng.random_range(-TANK_HALF.z..TANK_HALF.z) * 0.8,
    )
}

fn random_velocity(max_speed: f32) -> Vec3 {
    let mut rng = rand::rng();
    let dir = Vec3::new(
        rng.random_range(-1.0..1.0),
        rng.random_range(-0.2..0.2),
        rng.random_range(-1.0..1.0),
    );
    dir.normalize_or_zero() * rng.random_range(max_speed * 0.4..max_speed * 0.8)
}