mod atmosphere;
mod bubbles;
mod dither;
mod explore;
mod fauna;
mod flora;
mod food;
mod jellyfish;
mod mc_tables;
mod menu;
mod plankton;
mod meshes;
mod motes;
mod scenery;
mod sim;
mod terrain;

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins,
            bevy_egui::EguiPlugin::default(),
            dither::DitherPlugin,
            MaterialPlugin::<atmosphere::GodrayMaterial>::default(),
        ))
        // Setup only owns resources, camera and lights; the world
        // itself builds on the first Update frame via apply_mode.
        .add_systems(Startup, sim::setup)
        .add_systems(
            Update,
            (
                // Mode switch rebuilds everything; runs first.
                explore::apply_mode.run_if(explore::needs_rebuild),
                // Exploration-mode systems.
                (
                    explore::stream_chunks,
                    explore::swim_camera,
                    explore::swim_fish,
                )
                    .run_if(explore::in_explore),
                // Aquarium-mode systems; pick must land before orbit.
                (sim::pick_follow, sim::orbit_camera)
                    .chain()
                    .run_if(explore::in_aquarium),
                (
                    sim::sync_flock_size,
                    sim::sync_sharks,
                    sim::flock,
                    sim::shark_ai,
                    sim::move_birds,
                    jellyfish::sync_jellies,
                    jellyfish::pulse_jellies,
                    plankton::sync_krill,
                    plankton::move_krill,
                    food::drop_food,
                    food::move_food,
                    bubbles::move_bubbles,
                    motes::move_motes,
                    fauna::move_mantas,
                )
                    .run_if(explore::in_aquarium),
                // Shared across both modes.
                scenery::sway_kelp,
                atmosphere::sway_rays,
                atmosphere::spin_ceiling,
                explore::grab_cursor,
                dither::sync_screen_size,
            ).chain(),
        )
        // bevy_egui 0.43: UI systems must run inside the egui context pass,
        // after fonts are set up.
        .add_systems(bevy_egui::EguiPrimaryContextPass, menu::dev_menu)
        .run();
}