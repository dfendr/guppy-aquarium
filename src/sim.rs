//! The flock: CPU boids sim, player control, chase camera.

use bevy::ecs::message::MessageReader;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};
use bevy_egui::EguiContexts;
use rand::Rng;

use crate::clouds;
use crate::dither::DitherSettings;
use crate::sky;

pub const WORLD_RADIUS: f32 = 260.0;

const SEPARATION_RADIUS: f32 = 7.0;
const FLEE_RADIUS: f32 = 45.0;
const FLOCK_REST_RADIUS: f32 = 60.0;
const FLOCK_SPRING: f32 = 6.0;
const FLOCK_SPRING_MAX: f32 = 150.0;
const FLOCK_CHASE_RADIUS: f32 = 150.0;
const FLOCK_CHASE_GAIN: f32 = 0.5;
const FLOCK_CHASE_CLOSE_MAX: f32 = 8.0;
const FLOCK_CHASE_RESPONSE: f32 = 6.0;
const PREDATOR_FOLLOW_DISTANCE: f32 = 24.0;
const PREDATOR_COUNT: usize = 2;
const PREDATOR_SCALE: f32 = 2.5;
const PREDATOR_STEER: f32 = 3.0;
const PREDATOR_RECALL: f32 = 400.0;
const PREDATOR_STANDOFF: f32 = 50.0;
const PREDATOR_SPAWN_RANGE: std::ops::Range<f32> = 250.0..350.0;
const FLEE_FORCE: f32 = 2.5;
const MOUSE_SENSITIVITY: f32 = 0.0022;
const STICK_SENSITIVITY: f32 = 2.4;
const DEADZONE: f32 = 0.15;
const THRUST: f32 = 50.0;
const WIND_FLOCK_PUSH: f32 = 0.4;

// Superfly-style glide physics.
const GLIDE_GRAVITY: f32 = 26.0;
const GLIDE_FLAP_LIFT: f32 = 60.0;
const GLIDE_SINK: f32 = 7.0;
const GLIDE_MAX_FALL: f32 = 34.0;
const GLIDE_MIN_CRUISE: f32 = 12.0;
const GLIDE_WIND_DRIFT: f32 = 0.6;

/// Scaled sim step; the menu's time_scale drives slow motion.
pub fn sim_dt(time: &Time, settings: &SimSettings) -> f32 {
    time.delta_secs() * settings.time_scale
}

/// Horizontal wind from the menu's direction (degrees) and strength.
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
    pub predator: bool,
    pub wind_strength: f32,
    pub wind_yaw: f32,
    pub glide: bool,
    pub cloud_seed: u32,
    /// Anchor distance ahead of the player. Playtest dial: the cloud
    /// stranded far ahead at the old hardcode of 130.
    pub flock_lead: f32,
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
            predator: false,
            wind_strength: 4.0,
            wind_yaw: 35.0,
            glide: false,
            cloud_seed: 1337,
            flock_lead: 60.0,
        }
    }
}

#[derive(Component)]
pub struct Velocity(pub Vec3);

#[derive(Component)]
pub struct Player;

/// AI hunter: chases the flock, birds flee it.
#[derive(Component)]
pub struct Predator;

#[derive(Resource)]
pub struct BirdAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
    pub predator_material: Handle<StandardMaterial>,
}

/// Chase cam tuning; exposed as dev-menu sliders.
#[derive(Resource)]
pub struct CameraRig {
    pub distance: f32,
    pub height: f32,
    pub stiffness: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            distance: 14.0,
            height: 5.0,
            stiffness: 12.0,
        }
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(SimSettings::default());
    commands.insert_resource(CameraRig::default());
    clouds::init(&mut commands, &mut meshes, &mut materials);

    let mesh = meshes.add(Cone::default());
    let material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.93, 0.93, 0.96),
        ..default()
    });
    let player_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.55, 0.12),
        ..default()
    });
    let predator_material = materials.add(StandardMaterial {
        // Dark maroon reads as "hunter" under the dither ramp.
        base_color: Color::srgb(0.3, 0.07, 0.07),
        ..default()
    });
    commands.insert_resource(BirdAssets {
        mesh: mesh.clone(),
        material: material.clone(),
        predator_material,
    });

    let camera = commands
        .spawn((
            Camera3d::default(),
            Camera {
                clear_color: Color::srgb(0.55, 0.68, 0.85).into(),
                ..default()
            },
            // Sky shell sits at 880; clouds wrap within 800 of the camera.
            Projection::Perspective(PerspectiveProjection {
                far: 3000.0,
                ..default()
            }),
            DitherSettings::default(),
            Transform::from_xyz(0.0, 24.0, 70.0).looking_at(Vec3::ZERO, Vec3::Y),
        ))
        .id();
    sky::spawn_sky(&mut commands, &mut meshes, &mut materials, &mut images, camera);

    commands.spawn((
        DirectionalLight {
            illuminance: 2_500.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.0, 0.5, 0.0)),
    ));

    commands.spawn(AmbientLight {
        color: Color::srgb(0.65, 0.75, 0.95),
        brightness: 0.35,
        ..default()
    });

    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(player_material),
        Transform {
            translation: Vec3::new(0.0, 30.0, 0.0),
            // Bigger than the flock reads as "the one" under the dither.
            scale: Vec3::splat(1.5),
            ..default()
        },
        Velocity(Vec3::new(0.0, 0.0, -20.0)),
        Player,
    ));
}

/// Reconcile live bird count with the menu slider.
pub fn sync_flock_size(
    mut commands: Commands,
    birds: Query<Entity, (With<Velocity>, Without<Player>)>,
    player: Option<Single<&Transform, With<Player>>>,
    settings: Res<SimSettings>,
    assets: Res<BirdAssets>,
) {
    let current = birds.iter().count();
    let target = settings.flock_size;

    // New birds appear around the player, wherever they are.
    let anchor = player
        .map(|t| t.translation)
        .unwrap_or(Vec3::new(0.0, 30.0, 0.0));

    if current < target {
        for _ in current..target {
            commands.spawn((
                Mesh3d(assets.mesh.clone()),
                MeshMaterial3d(assets.material.clone()),
                Transform::from_translation(random_position(anchor)),
                Velocity(random_velocity(settings.max_speed)),
            ));
        }
    } else if current > target {
        let mut removable: Vec<Entity> = birds.iter().collect();
        removable.reverse();
        for entity in removable.into_iter().take(current - target) {
            commands.entity(entity).despawn();
        }
    }
}

/// Mouse (pointer locked) or left stick steers, W/S or triggers set speed,
/// Tab or South flips between flock member and predator.
pub fn player_control(
    mut contexts: EguiContexts,
    mut mouse_motion: MessageReader<MouseMotion>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut gamepads: Query<&mut Gamepad>,
    mut cursor: Single<&mut CursorOptions>,
    mut q: Query<(&mut Velocity, &Transform), With<Player>>,
    mut settings: ResMut<SimSettings>,
    time: Res<Time>,
) {
    if mouse.just_pressed(MouseButton::Left) {
        // Don't steal the pointer from the egui menu.
        let egui_wants = contexts
            .ctx_mut()
            .map(|ctx| ctx.egui_wants_pointer_input())
            .unwrap_or(false);
        if !egui_wants {
            cursor.visible = false;
            cursor.grab_mode = CursorGrabMode::Locked;
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }

    // Drain mouse events but steer only while the pointer is grabbed.
    let locked = cursor.grab_mode == CursorGrabMode::Locked;
    let mut yaw = 0.0;
    let mut pitch = 0.0;
    for ev in mouse_motion.read() {
        if locked {
            yaw -= ev.delta.x * MOUSE_SENSITIVITY;
            pitch -= ev.delta.y * MOUSE_SENSITIVITY;
        }
    }

    let mut throttle = 0.0;
    let mut flap = false;
    let dt = sim_dt(&time, &settings);
    for gamepad in &mut gamepads {
        let lx = gamepad.get(GamepadAxis::LeftStickX).unwrap_or(0.0);
        let ly = gamepad.get(GamepadAxis::LeftStickY).unwrap_or(0.0);
        if lx.abs() > DEADZONE {
            yaw -= lx * STICK_SENSITIVITY * dt;
        }
        if ly.abs() > DEADZONE {
            pitch -= ly * STICK_SENSITIVITY * dt;
        }
        if let Some(trigger) = gamepad.get(GamepadButton::RightTrigger2) {
            throttle += trigger;
        }
        if let Some(trigger) = gamepad.get(GamepadButton::LeftTrigger2) {
            throttle -= trigger;
        }
        if gamepad.just_pressed(GamepadButton::South) {
            settings.predator = !settings.predator;
        }
        if gamepad.just_pressed(GamepadButton::North) {
            settings.glide = !settings.glide;
        }
        // Hold B/East to beat the wings.
        if gamepad.pressed(GamepadButton::East) {
            flap = true;
        }
    }

    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        throttle += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        throttle -= 1.0;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        yaw -= 1.5 * dt;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        yaw += 1.5 * dt;
    }
    if keys.just_pressed(KeyCode::Tab) {
        settings.predator = !settings.predator;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        settings.glide = !settings.glide;
    }
    if keys.pressed(KeyCode::Space) {
        flap = true;
    }

    let wind = wind_vector(&settings);
    for (mut velocity, transform) in &mut q {
        // Pitch around the bird's own right keeps turns predictable.
        let right = transform.rotation * Vec3::X;
        velocity.0 = Quat::from_axis_angle(Vec3::Y, yaw) * velocity.0;
        velocity.0 = Quat::from_axis_angle(right, pitch) * velocity.0;

        if settings.glide {
            glide_step(&mut velocity.0, flap, wind, dt);
        }

        if throttle != 0.0 {
            let speed = velocity.0.length();
            let speed =
                (speed + throttle * THRUST * dt).clamp(settings.min_speed, settings.max_speed);
            velocity.0 = velocity.0.normalize_or_zero() * speed;
        }

        if !settings.glide && velocity.0.length_squared() < 1e-4 {
            velocity.0 = Vec3::Z * settings.min_speed;
        }
    }
}

/// Superfly-style fall: gravity pulls, flapping lifts, and fast enough air
/// slows the sink to a glide. Wind drifts the glider sideways.
fn glide_step(velocity: &mut Vec3, flap: bool, wind: Vec3, dt: f32) {
    velocity.y -= GLIDE_GRAVITY * dt;
    if flap {
        velocity.y += GLIDE_FLAP_LIFT * dt;
    }

    // Wings only catch air while moving forward.
    let horizontal = Vec3::new(velocity.x, 0.0, velocity.z);
    if velocity.y < 0.0 && horizontal.length() >= GLIDE_MIN_CRUISE {
        velocity.y = velocity.y.max(-GLIDE_SINK);
    }
    velocity.y = velocity.y.max(-GLIDE_MAX_FALL);
    velocity.x += wind.x * GLIDE_WIND_DRIFT * dt;
    velocity.z += wind.z * GLIDE_WIND_DRIFT * dt;
}

/// Classic separation / alignment / cohesion plus a soft world boundary and
/// a flee force when predator mode is on.
pub fn flock(
    mut q: Query<(
        Entity,
        &mut Velocity,
        &Transform,
        Option<&Player>,
        Option<&Predator>,
    )>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    // Snapshot everyone (player included) so the flock can orbit the player
    // without conflicting borrows. Predators are tracked separately as
    // flee threats and stay out of the neighbor snapshot.
    let mut snapshot: Vec<(Entity, Vec3, Vec3)> = Vec::new();
    let mut predators: Vec<Vec3> = Vec::new();
    let mut player_pos = None;
    let mut player_anchor: Option<(Vec3, Vec3)> = None;
    for (entity, velocity, transform, maybe_player, maybe_predator) in q.iter() {
        if maybe_player.is_some() {
            player_pos = Some(transform.translation);
            // Anchor sits ahead of the player so the flock leads the view.
            let forward = velocity.0.normalize_or_zero();
            player_anchor = Some((
                transform.translation + forward * settings.flock_lead,
                velocity.0,
            ));
        }
        if maybe_predator.is_some() {
            predators.push(transform.translation);
            continue;
        }
        snapshot.push((entity, transform.translation, velocity.0));
    }

    let dt = sim_dt(&time, &settings);
    let wind = wind_vector(&settings);
    let max_force = settings.max_speed * 2.5;

    for (entity, mut velocity, transform, maybe_player, maybe_predator) in &mut q {
        if maybe_player.is_some() || maybe_predator.is_some() {
            // Player is steered by player_control, predators by predator_ai.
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

        // Wind nudges the flock downwind.
        steer += wind * WIND_FLOCK_PUSH;

        // Soft boundary pulls strays back toward the anchor (the player).
        let anchor = player_pos.unwrap_or(Vec3::ZERO);
        let offset = pos - anchor;
        let over = offset.length() - WORLD_RADIUS * 0.75;
        if over > 0.0 {
            steer += -offset.normalize_or_zero() * over * 3.0;
        }

        let mut cap = settings.max_speed;

        // AI predators scatter nearby birds.
        for &predator_pos in &predators {
            let away = pos - predator_pos;
            let dist = away.length();
            if dist > 0.0 && dist < FLEE_RADIUS {
                let urgency = 1.0 - dist / FLEE_RADIUS;
                steer += away.normalize() * settings.max_speed * FLEE_FORCE * urgency;
            }
        }

        if settings.predator {
            if let Some(player_pos) = player_pos {
                let away = pos - player_pos;
                let dist = away.length();
                if dist > 0.0 && dist < FLEE_RADIUS {
                    let urgency = 1.0 - dist / FLEE_RADIUS;
                    steer += away.normalize() * settings.max_speed * FLEE_FORCE * urgency;
                }
            }
        } else if let Some((anchor, player_vel)) = player_anchor {
            // Soft spring keeps the flock centered on the anchor ahead,
            // wind or no wind. Stragglers match the player's speed and
            // close gently — no boost, so they never rocket past.
            let to_anchor = anchor - pos;
            let dist = to_anchor.length();
            if dist > FLOCK_REST_RADIUS {
                let pull = ((dist - FLOCK_REST_RADIUS) * FLOCK_SPRING).min(FLOCK_SPRING_MAX);
                steer += to_anchor / dist * pull;
            }
            if dist > FLOCK_CHASE_RADIUS {
                let closing = ((dist - FLOCK_CHASE_RADIUS) * FLOCK_CHASE_GAIN)
                    .min(FLOCK_CHASE_CLOSE_MAX);
                let chase = player_vel + to_anchor / dist * closing;
                cap = chase.length();
                let k = 1.0 - (-FLOCK_CHASE_RESPONSE * dt).exp();
                velocity.0 = velocity.0.lerp(chase, k);
            }
        }

        velocity.0 += steer * dt;
        if velocity.0.length_squared() < 1e-4 {
            velocity.0 = Vec3::Z * settings.min_speed;
        }
        velocity.0 = velocity
            .0
            .clamp_length_min(settings.min_speed)
            .clamp_length_max(cap);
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

/// Rigid chase cam: rotation mirrors the player's facing exactly so turns
/// never lag; only position springs toward its offset.
pub fn camera_follow(
    player: Single<&Transform, (With<Player>, Without<Camera3d>)>,
    player_velocity: Single<&Velocity, With<Player>>,
    mut camera: Single<&mut Transform, (With<Camera3d>, Without<Player>)>,
    rig: Res<CameraRig>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let dir = player_velocity.0.normalize_or_zero();
    let distance = if settings.predator {
        PREDATOR_FOLLOW_DISTANCE
    } else {
        rig.distance
    };
    let desired = player.translation - dir * distance + Vec3::Y * rig.height;

    let t = (rig.stiffness * sim_dt(&time, &settings)).min(1.0);
    camera.translation = camera.translation.lerp(desired, t);

    // Snap rotation onto the player: rotational lag is what reads as a
    // disconnected camera.
    camera.rotation = Transform::from_translation(camera.translation)
        .looking_at(player.translation, Vec3::Y)
        .rotation;
}

fn random_position(center: Vec3) -> Vec3 {
    let mut rng = rand::rng();
    let dir = Vec3::new(
        rng.random_range(-1.0..1.0),
        rng.random_range(-0.4..0.6),
        rng.random_range(-1.0..1.0),
    );
    // Spawn in a shell around the anchor so new birds appear near it.
    dir.normalize_or_zero() * rng.random_range(0.08..0.3) * WORLD_RADIUS + center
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

/// Spawn offset around `center` at hunter distance.
fn flank_position(center: Vec3) -> Vec3 {
    let mut rng = rand::rng();
    let dir = Vec3::new(
        rng.random_range(-1.0..1.0),
        rng.random_range(-0.2..0.5),
        rng.random_range(-1.0..1.0),
    );
    center + dir.normalize_or_zero() * rng.random_range(PREDATOR_SPAWN_RANGE)
}

/// Keeps PREDATOR_COUNT hunters aloft near the player.
pub fn sync_predators(
    mut commands: Commands,
    predators: Query<Entity, With<Predator>>,
    player: Option<Single<&Transform, With<Player>>>,
    settings: Res<SimSettings>,
    assets: Res<BirdAssets>,
) {
    let current = predators.iter().count();
    if current >= PREDATOR_COUNT {
        return;
    }
    let anchor = player.map(|t| t.translation).unwrap_or(Vec3::ZERO);
    for _ in current..PREDATOR_COUNT {
        commands.spawn((
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.predator_material.clone()),
            Transform::from_translation(flank_position(anchor))
                .with_scale(Vec3::splat(PREDATOR_SCALE)),
            Velocity(random_velocity(settings.max_speed)),
            Predator,
        ));
    }
}

/// Hunters seek the flock's center at flock speed; strays get recalled
/// near the player so the threat never leaves the scene.
pub fn predator_ai(
    mut q: Query<(&mut Velocity, &mut Transform), (With<Predator>, Without<Player>)>,
    birds: Query<&Transform, (With<Velocity>, Without<Player>, Without<Predator>)>,
    player: Single<&Transform, With<Player>>,
    settings: Res<SimSettings>,
    time: Res<Time>,
) {
    let mut center = Vec3::ZERO;
    let mut count = 0;
    for t in &birds {
        center += t.translation;
        count += 1;
    }
    let center = if count > 0 {
        center / count as f32
    } else {
        player.translation
    };

    let dt = sim_dt(&time, &settings);
    for (mut velocity, mut transform) in &mut q {
        if transform.translation.distance(player.translation) > PREDATOR_RECALL {
            transform.translation = flank_position(player.translation);
        }
        // Swoop-and-peel: stay off the chase cam, hunt from a distance.
        let standoff = transform.translation - player.translation;
        let desired = if standoff.length() < PREDATOR_STANDOFF {
            standoff.normalize_or_zero() * settings.max_speed
        } else {
            (center - transform.translation).normalize_or_zero() * settings.max_speed
        };
        let k = (PREDATOR_STEER * dt).min(1.0);
        velocity.0 = velocity.0.lerp(desired, k);
        velocity.0 = velocity.0.clamp_length_max(settings.max_speed);
    }
}