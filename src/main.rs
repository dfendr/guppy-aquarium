mod dither;
mod menu;
mod sim;

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins,
            bevy_egui::EguiPlugin::default(),
            dither::DitherPlugin,
        ))
        .add_systems(Startup, sim::setup)
        .add_systems(
            Update,
            (
                sim::orbit_camera,
                sim::flock,
                sim::shark_ai,
                sim::move_birds,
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