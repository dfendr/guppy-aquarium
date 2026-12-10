mod bubbles;
mod dither;
mod food;
mod mc_tables;
mod menu;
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
        ))
        .add_systems(Startup, sim::setup)
        .add_systems(Startup, (bubbles::init, motes::init))
        // Follow pick must land before the camera move.
        .add_systems(Update, (sim::pick_follow, sim::orbit_camera).chain())
        .add_systems(
            Update,
            (
                food::drop_food,
                sim::flock,
                sim::shark_ai,
                food::move_food,
                bubbles::move_bubbles,
                motes::move_motes,
                sim::move_birds,
                scenery::sway_kelp,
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