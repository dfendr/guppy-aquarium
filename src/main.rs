mod clouds;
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
        .add_systems(Startup, (sim::setup, clouds::spawn_clouds))
        .add_systems(
            Update,
            (
                sim::player_control,
                sim::flock,
                sim::move_birds,
                sim::camera_follow,
                sim::sync_flock_size,
                dither::sync_screen_size,
            ),
        )
        // bevy_egui 0.43: UI systems must run inside the egui context pass,
        // after fonts are set up.
        .add_systems(bevy_egui::EguiPrimaryContextPass, menu::dev_menu)
        .run();
}