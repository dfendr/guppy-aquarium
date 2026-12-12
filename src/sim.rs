//! Aquarium sim: fish boids in a tank, orbit camera, shark hunters.

use bevy::ecs::message::MessageReader;
use bevy::input::mouse::MouseMotion;
use bevy::{prelude::*, window::PrimaryWindow};
use bevy_egui::EguiContexts;
use rand::Rng;

use crate::dither::DitherSettings;
use crate::explore;
use crate::food;
use crate::meshes;
use core::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// Tank interior half-extents; fish turn before the glass.
pub const TANK_HALF: Vec3 = Vec3::new(130.0, 55.0, 85.0);

/// Aquarium water tint, fog range and ambient level. Shared with the
/// mode switch so a rebuilt tank matches the launch-time look.
pub const TANK_FOG: Color = Color::srgb(0.01, 0.1, 0.17);
pub const TANK_FOG_START: f32 = 130.0;
pub const TANK_FOG_END: f32 = 620.0;
pub const TANK_AMBIENT: f32 = 0.7;

/// Wrap a point back inside the glass on all three axes.
pub fn wrap_to_tank(point: Vec3) -> Vec3 {
    Vec3::new(
        (point.x + TANK_HALF.x).rem_euclid(TANK_HALF.x * 2.0) - TANK_HALF.x,
        (point.y + TANK_HALF.y).rem_euclid(TANK_HALF.y * 2.0) - TANK_HALF.y,
        (point.z + TANK_HALF.z).rem_euclid(TANK_HALF.z * 2.0) - TANK_HALF.z,
    )
}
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
/// Sharks read larger than fish: longer mesh times a bigger scale.
const SHARK_SCALE: f32 = 4.0;
/// Seb's fish hold ~1% of the flock frame; ours were 0.2%.
const FISH_SCALE: f32 = 4.0;
const SHARK_SPEED: f32 = 1.15;
const SHARK_STEER: f32 = 2.0;

const ORBIT_PITCH_LIMIT: f32 = 1.35;
const ORBIT_ZOOM_MIN: f32 = 50.0;
const ORBIT_ZOOM_MAX: f32 = 500.0;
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
    /// Hue gap (degrees) within which fish still school together.
    pub colour_match: f32,
    pub time_scale: f32,
    pub wind_strength: f32,
    pub wind_yaw: f32,
    /// Live swarm sizes for the jellyfish and krill clouds.
    pub jelly_count: usize,
    pub krill_count: usize,
}

impl Default for SimSettings {
    fn default() -> Self {
        Self {
            flock_size: 300,
            max_speed: 44.0,
            min_speed: 10.0,
            perception: 16.0,
            separation: 1.6,
            alignment: 1.0,
            cohesion: 0.8,
            colour_match: 20.0,
            time_scale: 1.0,
            wind_strength: 4.0,
            wind_yaw: 35.0,
            jelly_count: crate::jellyfish::JELLY_DEFAULT,
            krill_count: crate::plankton::KRILL_DEFAULT,
        }
    }
}

#[derive(Component)]
pub struct Velocity(pub Vec3);

/// AI hunter: chases the nearest fish, fish flee it.
#[derive(Component)]
pub struct Shark;

/// Full-height rock pillar; fish steer around it (Seb Lague port).
#[derive(Component)]
pub struct Obstacle(pub f32);

/// Seb Lague's candidate steer directions: +-45/90/135 degrees and back.
const AVOID_ANGLES: [f32; 7] = [
    FRAC_PI_4,
    -FRAC_PI_4,
    FRAC_PI_2,
    -FRAC_PI_2,
    3.0 * FRAC_PI_4,
    -3.0 * FRAC_PI_4,
    PI,
];
const AVOID_DIST: f32 = 45.0;
const AVOID_WEIGHT: f32 = 2.5;
/// Sphere-cast stand-in: fish body radius for obstacle probes.
const BODY_RADIUS: f32 = 2.0;

#[derive(Resource)]
pub struct BirdAssets {
    pub mesh: Handle<Mesh>,
    pub shark_mesh: Handle<Mesh>,
    pub fish_materials: Vec<Handle<StandardMaterial>>,
    pub shark_material: Handle<StandardMaterial>,
    /// Palette hues; rolls per launch.
    pub hues: Vec<f32>,
}

/// Palette hue in degrees; fish school with nearby shades only.
#[derive(Component)]
pub struct Colour(pub f32);

/// Hues roll per launch: fixed offsets around a random base.
const HUE_OFFSETS: [f32; 6] = [16.0, 0.0, 330.0, 154.0, 170.0, 192.0];

/// Wraparound hue gap in degrees.
fn hue_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.0;
    d.min(360.0 - d)
}

/// Orbit cam tuning; exposed as dev-menu sliders.
#[derive(Resource)]
pub struct CameraRig {
    pub distance: f32,
    pub stiffness: f32,
    /// Idle screensaver orbit rate in radians per second.
    pub orbit_speed: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            distance: 200.0,
            stiffness: 8.0,
            orbit_speed: 0.03,
        }
    }
}

/// Orbit bounds, shared with the dev menu so they cannot drift.
pub const ZOOM_RANGE: std::ops::RangeInclusive<f32> = ORBIT_ZOOM_MIN..=ORBIT_ZOOM_MAX;

/// Max pointer travel (px) that still counts as a click, not a drag.
const CLICK_SLOP: f32 = 5.0;
/// Cursor-ray pick radius for a fish.
const PICK_RADIUS: f32 = 6.0;

/// Seconds without input before the screensaver drift begins.
const IDLE_DELAY: f32 = 8.0;
/// Seconds the drift takes to ease up to full rate.
const IDLE_RAMP: f32 = 6.0;

/// Third-person target; None orbits the tank center.
#[derive(Resource, Default)]
pub struct FollowTarget(pub Option<Entity>);

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(SimSettings::default());
    commands.insert_resource(CameraRig::default());
    commands.insert_resource(FollowTarget::default());
    // Exploration-mode state; the world builds itself on first frame.
    commands.insert_resource(explore::WorldMode::startup());
    commands.insert_resource(explore::UiState::default());
    commands.insert_resource(explore::SwimLook::default());
    commands.insert_resource(explore::ChunkManager::default());
    food::init(&mut commands, &mut meshes, &mut materials);

    let mesh = meshes::fish_mesh(&mut meshes);
    let shark_mesh = meshes::shark_mesh(&mut meshes);
    // Muted tropical shades with a faint self-glow, so fish stay
    // legible in the deep fog. The palette rolls per launch.
    let base_hue = rand::rng().random_range(0.0..360.0);
    let hues: Vec<f32> = HUE_OFFSETS.iter().map(|o| (base_hue + *o) % 360.0).collect();
    let fish_materials: Vec<Handle<StandardMaterial>> = hues
        .iter()
        .map(|&hue| {
            materials.add(StandardMaterial {
                base_color: Color::hsv(hue, 0.65, 0.92),
                // Emissive wants linear; .into() converts from sRGB.
                emissive: Color::hsv(hue, 0.7, 0.3).into(),
                double_sided: true,
                ..default()
            })
        })
        .collect();
    let shark_material = materials.add(StandardMaterial {
        // Near-black slate: a silhouette against the water.
        base_color: Color::srgb(0.06, 0.09, 0.14),
        double_sided: true,
        ..default()
    });
    commands.insert_resource(BirdAssets {
        mesh: mesh.clone(),
        shark_mesh: shark_mesh.clone(),
        fish_materials,
        shark_material,
        hues,
    });

    // Own the egui context on this camera: bevy_egui's auto-creation
    // races stray camera entities and can strand the screen rect.
    commands.insert_resource(bevy_egui::EguiGlobalSettings {
        auto_create_primary_context: false,
        ..default()
    });
    commands.spawn((
        Camera3d::default(),
        Camera {
            // Luminous deep water; the dither pass restyles it.
            clear_color: TANK_FOG.into(),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            far: 3000.0,
            ..default()
        }),
        // Underwater depth cue.
        DistanceFog {
            color: TANK_FOG,
            falloff: FogFalloff::Linear {
                start: TANK_FOG_START,
                end: TANK_FOG_END,
            },
            ..default()
        },
        DitherSettings::default(),
        // Pin the egui context here: auto-creation is off above.
        bevy_egui::EguiContext::default(),
        bevy_egui::PrimaryEguiContext,
        // Matches the yaw=0 orbit pose: no first-frame lerp jump.
        Transform::from_xyz(0.0, 0.0, 200.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        DirectionalLight {
            // Cool sunlight filtered down through the water column.
            illuminance: 2_600.0,
            color: Color::srgb(0.8, 0.92, 1.0),
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.0, 0.5, 0.0)),
    ));

    commands.spawn(AmbientLight {
        color: Color::srgb(0.35, 0.52, 0.68),
        brightness: TANK_AMBIENT,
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
            let mut rng = rand::rng();
            let idx = rng.random_range(0..assets.fish_materials.len());
            // Per-fish size jitter breaks the clone look.
            let scale = FISH_SCALE * rng.random_range(0.85..1.2);
            commands.spawn((
                Mesh3d(assets.mesh.clone()),
                MeshMaterial3d(assets.fish_materials[idx].clone()),
                Transform::from_translation(random_position())
                    .with_scale(Vec3::splat(scale)),
                Velocity(random_velocity(settings.max_speed)),
                Colour(assets.hues[idx]),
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

/// Click (not drag) picks a fish to follow; water click or Esc releases.
pub fn pick_follow(
    mut contexts: EguiContexts,
    mut mouse_motion: MessageReader<MouseMotion>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    fish: Query<(Entity, &Transform), (With<Velocity>, Without<Shark>)>,
    mut follow: ResMut<FollowTarget>,
    mut drag_dist: Local<f32>,
) {
    let egui_over = contexts
        .ctx_mut()
        .map(|ctx| ctx.egui_wants_pointer_input())
        .unwrap_or(false);
    if mouse.just_pressed(MouseButton::Left) {
        *drag_dist = 0.0;
    }
    let dragging = mouse.pressed(MouseButton::Left) && !egui_over;
    for ev in mouse_motion.read() {
        if dragging {
            *drag_dist += ev.delta.length();
        }
    }
    if mouse.just_released(MouseButton::Left) && !egui_over && *drag_dist < CLICK_SLOP {
        follow.0 = pick_fish(&windows, &camera_q, &fish);
    }
    if keys.just_pressed(KeyCode::Escape) {
        follow.0 = None;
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
    mut follow: ResMut<FollowTarget>,
    // Without<Camera3d> keeps this disjoint from the mut camera Transform.
    fish: Query<(Entity, &Transform), (With<Velocity>, Without<Shark>, Without<Camera3d>)>,
    settings: Res<SimSettings>,
    time: Res<Time>,
    mut yaw: Local<f32>,
    mut pitch: Local<f32>,
    mut idle: Local<f32>,
) {
    let egui_over = contexts
        .ctx_mut()
        .map(|ctx| ctx.egui_wants_pointer_input())
        .unwrap_or(false);
    let dragging = mouse.pressed(MouseButton::Left) && !egui_over;

    let mut active = mouse.just_pressed(MouseButton::Left)
        || mouse.just_pressed(MouseButton::Right)
        || mouse.just_pressed(MouseButton::Middle);
    for ev in mouse_motion.read() {
        active = true;
        if !dragging {
            continue;
        }
        *yaw -= ev.delta.x * MOUSE_SENSITIVITY;
        *pitch -= ev.delta.y * MOUSE_SENSITIVITY;
    }

    for ev in wheel.read() {
        active = true;
        rig.distance -= ev.y * ZOOM_STEP;
    }

    let dt = time.delta_secs();
    for gamepad in &gamepads {
        let rx = gamepad.get(GamepadAxis::RightStickX).unwrap_or(0.0);
        let ry = gamepad.get(GamepadAxis::RightStickY).unwrap_or(0.0);
        if rx.abs() > DEADZONE {
            active = true;
            *yaw -= rx * STICK_SENSITIVITY * dt;
        }
        if ry.abs() > DEADZONE {
            active = true;
            *pitch -= ry * STICK_SENSITIVITY * dt;
        }
        if let Some(trigger) = gamepad.get(GamepadButton::RightTrigger2) {
            active = true;
            rig.distance += trigger * ZOOM_RATE * dt;
        }
        if let Some(trigger) = gamepad.get(GamepadButton::LeftTrigger2) {
            active = true;
            rig.distance -= trigger * ZOOM_RATE * dt;
        }
    }
    rig.distance = rig.distance.clamp(ORBIT_ZOOM_MIN, ORBIT_ZOOM_MAX);

    *pitch = pitch.clamp(-ORBIT_PITCH_LIMIT, ORBIT_PITCH_LIMIT);

    // Screensaver drift: a slow orbit that eases in when idle.
    if active {
        *idle = 0.0;
    } else {
        *idle += dt;
    }
    let ramp = ((*idle - IDLE_DELAY) / IDLE_RAMP).clamp(0.0, 1.0);
    *yaw += ramp * ramp * rig.orbit_speed * dt;

    // yaw=0 sits on +Z, matching the spawn pose.
    let offset = Vec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ) * rig.distance;

    let dt = sim_dt(&time, &settings);
    let t = (rig.stiffness * dt).min(1.0);
    // Follow a fish when picked; a despicked fish falls back to center.
    let target = match follow.0 {
        Some(e) => match fish.get(e) {
            Ok((_, t)) => t.translation,
            Err(_) => {
                follow.0 = None;
                Vec3::ZERO
            }
        },
        None => Vec3::ZERO,
    };
    camera.translation = camera.translation.lerp(target + offset, t);
    camera.rotation = Transform::from_translation(camera.translation)
        .looking_at(target, Vec3::Y)
        .rotation;
}

/// Nearest fish within PICK_RADIUS of the cursor ray, if any.
fn pick_fish(
    windows: &Query<&Window, With<PrimaryWindow>>,
    camera_q: &Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    fish: &Query<(Entity, &Transform), (With<Velocity>, Without<Shark>)>,
) -> Option<Entity> {
    let Ok(window) = windows.single() else {
        return None;
    };
    let cursor = window.cursor_position()?;
    let Ok((camera, transform)) = camera_q.single() else {
        return None;
    };
    let ray = camera.viewport_to_world(transform, cursor).ok()?;
    let dir = Vec3::from(ray.direction);
    let mut best: Option<(f32, Entity)> = None;
    for (entity, t) in fish.iter() {
        let to = t.translation - ray.origin;
        let along = to.dot(dir);
        if along < 0.0 {
            continue;
        }
        let off = (to - dir * along).length();
        if off < PICK_RADIUS && best.map_or(true, |(bo, _)| off < bo) {
            best = Some((off, entity));
        }
    }
    best.map(|(_, e)| e)
}

/// Classic separation / alignment / cohesion plus wall avoidance,
/// shark flee, and food seeking.
pub fn flock(
    mut commands: Commands,
    mut q: Query<(Entity, &mut Velocity, &Transform, Option<&Shark>, Option<&Colour>)>,
    pellets: Query<(Entity, &Transform), With<food::Food>>,
    pillars: Query<(&Transform, &Obstacle), With<Obstacle>>,
    settings: Res<SimSettings>,
    terrain: Res<crate::terrain::Terrain>,
    time: Res<Time>,
) {
    // Snapshot everyone so fish can react without conflicting borrows.
    // Sharks are tracked separately as flee threats.
    let mut snapshot: Vec<(Entity, Vec3, Vec3, f32)> = Vec::new();
    let mut sharks: Vec<Vec3> = Vec::new();
    for (entity, velocity, transform, maybe_shark, colour) in q.iter() {
        if maybe_shark.is_some() {
            sharks.push(transform.translation);
            continue;
        }
        let hue = colour.map_or(0.0, |c| c.0);
        snapshot.push((entity, transform.translation, velocity.0, hue));
    }
    let pellets: Vec<(Entity, Vec3)> = pellets
        .iter()
        .map(|(e, t)| (e, t.translation))
        .collect();
    let obstacles = obstacle_positions(pillars);
    // Threats the fish bolt from: sharks close.
    let threats: Vec<(Vec3, f32, f32)> =
        sharks.iter().map(|p| (*p, FLEE_RADIUS, FLEE_FORCE)).collect();

    let dt = sim_dt(&time, &settings);
    let current = wind_vector(&settings);
    let max_force = settings.max_speed * 2.5;

    for (entity, mut velocity, transform, maybe_shark, colour) in &mut q {
        if maybe_shark.is_some() {
            // Sharks are steered by shark_ai, not by the flock.
            continue;
        }
        let my_hue = colour.map_or(0.0, |c| c.0);
        let pos = transform.translation;
        let mut center = Vec3::ZERO;
        let mut avg_velocity = Vec3::ZERO;
        let mut separation = Vec3::ZERO;
        let mut neighbors = 0;

        for &(other, other_pos, other_velocity, other_hue) in &snapshot {
            if other == entity {
                continue;
            }
            let delta = pos - other_pos;
            let dist = delta.length();
            if dist == 0.0 || dist > settings.perception {
                continue;
            }
            if dist < SEPARATION_RADIUS {
                separation += delta / (dist * dist);
            }
            // Seb Lague's colour rule: only nearby shades join the school.
            if hue_gap(my_hue, other_hue) > settings.colour_match {
                continue;
            }
            neighbors += 1;
            center += other_pos;
            avg_velocity += other_velocity;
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

        // Bed and cave walls: push along the rock normal.
        steer += terrain.push(pos);

        // Predators scatter nearby fish.
        for &(threat_pos, radius, force) in &threats {
            let away = pos - threat_pos;
            let dist = away.length();
            if dist > 0.0 && dist < radius {
                let urgency = 1.0 - dist / radius;
                steer += away.normalize() * settings.max_speed * force * urgency;
            }
        }

        // Seb Lague port: when the heading is blocked, steer toward
        // the first clear candidate direction.
        let heading = Vec2::new(velocity.0.x, velocity.0.z);
        if heading.length_squared() > 1e-6 {
            if let Some(dir) = avoid_dir(pos, heading.normalize(), &obstacles) {
                let desired = Vec3::new(dir.x, 0.0, dir.y) * settings.max_speed;
                steer += (desired - velocity.0).clamp_length_max(max_force) * AVOID_WEIGHT;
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
            // Basis from velocity: no roll; mesh forward is +Z.
            let forward = velocity.0.normalize();
            let right = Vec3::Y.cross(forward);
            let right = if right.length_squared() < 1e-6 {
                Vec3::X
            } else {
                right.normalize()
            };
            let up = forward.cross(right);
            transform.rotation =
                Quat::from_mat3(&Mat3::from_cols(right, up, forward));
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
            Mesh3d(assets.shark_mesh.clone()),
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
    pillars: Query<(&Transform, &Obstacle), With<Obstacle>>,
    settings: Res<SimSettings>,
    terrain: Res<crate::terrain::Terrain>,
    time: Res<Time>,
) {
    let obstacles = obstacle_positions(pillars);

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
        // Same pillar probe as the fish: never hunt head-on into rock.
        let heading = Vec2::new(velocity.0.x, velocity.0.z);
        let mut desired = (target - transform.translation).normalize_or_zero() * max_speed;
        if heading.length_squared() > 1e-6 {
            if let Some(dir) = avoid_dir(transform.translation, heading.normalize(), &obstacles) {
                desired = Vec3::new(dir.x, 0.0, dir.y) * max_speed;
            }
        }

        let k = (SHARK_STEER * dt).min(1.0);
        velocity.0 = velocity.0.lerp(desired, k);
        // Same bed push as the fish: sharks don't grind rock.
        velocity.0 += terrain.push(transform.translation) * dt;
        velocity.0 = velocity
            .0
            .clamp_length_min(settings.min_speed)
            .clamp_length_max(max_speed);
    }
}

/// Flatten pillars into (center_xz, radius) for probes.
fn obstacle_positions(pillars: Query<(&Transform, &Obstacle), With<Obstacle>>) -> Vec<(Vec2, f32)> {
    pillars
        .iter()
        .map(|(t, o)| (t.translation.xz(), o.0))
        .collect()
}

/// Seb Lague's sphere cast: when `heading` is blocked, the first clear
/// detour direction; None when clear or all candidates fail.
fn avoid_dir(pos: Vec3, heading: Vec2, obstacles: &[(Vec2, f32)]) -> Option<Vec2> {
    if path_clear(pos, heading, obstacles) {
        return None;
    }
    AVOID_ANGLES
        .iter()
        .map(|&angle| Vec2::from_angle(angle).rotate(heading))
        .find(|&dir| path_clear(pos, dir, obstacles))
}

/// True when probes along `dir` stay clear of every pillar. Seb Lague's
/// sphere cast, done analytically.
fn path_clear(pos: Vec3, dir: Vec2, obstacles: &[(Vec2, f32)]) -> bool {
    let start = Vec2::new(pos.x, pos.z);
    for t in [AVOID_DIST / 3.0, AVOID_DIST * 2.0 / 3.0, AVOID_DIST] {
        let probe = start + dir * t;
        for &(center, radius) in obstacles {
            if (probe - center).length() < radius + BODY_RADIUS {
                return false;
            }
        }
    }
    true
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

