mod atmosphere;
mod bubbles;
mod dither;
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
        .add_systems(Startup, sim::setup)
        .add_systems(Startup, (bubbles::init, motes::init, plankton::init, fauna::init))
        .add_systems(Startup, atmosphere::init)
        // Follow pick must land before the camera move.
        .add_systems(Update, (sim::pick_follow, sim::orbit_camera).chain())
        .add_systems(
            Update,
            (
                food::drop_food,
                sim::flock,
                sim::shark_ai,
                jellyfish::sync_jellies,
                jellyfish::pulse_jellies,
                plankton::sync_krill,
                plankton::move_krill,
                food::move_food,
                bubbles::move_bubbles,
                motes::move_motes,
                sim::move_birds,
                fauna::move_mantas,
                scenery::sway_kelp,
                atmosphere::sway_rays,
                atmosphere::spin_ceiling,
                sim::sync_flock_size,
                sim::sync_sharks,
                dither::sync_screen_size,
            ),
        )
        // bevy_egui 0.43: UI systems must run inside the egui context pass,
        // after fonts are set up.
        .add_systems(bevy_egui::EguiPrimaryContextPass, menu::dev_menu)
        .run();
}