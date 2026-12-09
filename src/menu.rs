//! Dev menu: live sim tuning plus the dither look.

use bevy::prelude::*;
use bevy_egui::egui;
use bevy_egui::EguiContexts;
use rand::Rng;

use crate::dither::{DitherSettings, OBRA_RAMP_HIGH, OBRA_RAMP_LOW};
use crate::sim::{CameraRig, SimSettings};

/// Upper bound for the cloud seed slider and reseed.
const SEED_MAX: u32 = 9999;

pub fn dev_menu(
    mut contexts: EguiContexts,
    mut settings: ResMut<SimSettings>,
    mut rig: ResMut<CameraRig>,
    mut cameras: Query<&mut DitherSettings>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    egui::Window::new("boids dev").show(&ctx, |ui| {
        ui.add(egui::Slider::new(&mut settings.flock_size, 10..=1200).text("flock size"));
        // Cross-bound the speed sliders so min never exceeds max.
        let min = settings.min_speed;
        ui.add(egui::Slider::new(&mut settings.max_speed, min..=80.0).text("max speed"));
        let max = settings.max_speed;
        ui.add(egui::Slider::new(&mut settings.min_speed, 0.0..=max).text("min speed"));
        ui.add(egui::Slider::new(&mut settings.perception, 2.0..=60.0).text("perception"));
        ui.add(egui::Slider::new(&mut settings.cohesion, 0.0..=3.0).text("cohesion"));
        ui.add(egui::Slider::new(&mut settings.alignment, 0.0..=3.0).text("alignment"));
        ui.add(egui::Slider::new(&mut settings.separation, 0.0..=4.0).text("separation"));
        ui.add(egui::Slider::new(&mut settings.time_scale, 0.1..=3.0).text("time scale"));
        ui.checkbox(&mut settings.predator, "predator mode (Tab)");
        ui.checkbox(&mut settings.glide, "glide mode (G)");
        // Playtest dial: cloud stranded far ahead at the old hardcode.
        ui.add(egui::Slider::new(&mut settings.flock_lead, 0.0..=250.0).text("flock lead"));

        ui.separator();
        // Camera dials: play, tune, read the values back to me.
        ui.add(egui::Slider::new(&mut rig.distance, 6.0..=40.0).text("cam dist"));
        ui.add(egui::Slider::new(&mut rig.height, 0.0..=15.0).text("cam height"));
        ui.add(egui::Slider::new(&mut rig.stiffness, 2.0..=30.0).text("cam follow"));

        ui.separator();
        ui.add(egui::Slider::new(&mut settings.wind_strength, 0.0..=20.0).text("wind"));
        ui.add(egui::Slider::new(&mut settings.wind_yaw, 0.0..=360.0).text("wind dir"));

        ui.separator();
        // Cloud field seed; the reseed button rolls a fresh sky.
        ui.add(egui::Slider::new(&mut settings.cloud_seed, 0..=SEED_MAX).text("cloud seed"));
        if ui.button("reseed").clicked() {
            settings.cloud_seed = rand::rng().random_range(0..=SEED_MAX);
        }

        ui.separator();

        for mut dither in &mut cameras {
            // enabled is f32 for the shader uniform; checkbox wants bool.
            let mut dither_on = dither.enabled > 0.5;
            if ui.checkbox(&mut dither_on, "dither").changed() {
                dither.enabled = if dither_on { 1.0 } else { 0.0 };
            }
            ui.add(egui::Slider::new(&mut dither.levels, 2.0..=8.0).text("levels"));
            ui.add(egui::Slider::new(&mut dither.dither_amount, 0.0..=2.0).text("dither"));

            ui.horizontal(|ui| {
                if ui.button("Obra Dinn").clicked() {
                    dither.ramp_low = OBRA_RAMP_LOW;
                    dither.ramp_high = OBRA_RAMP_HIGH;
                }
                if ui.button("Paper").clicked() {
                    dither.ramp_low = Vec4::new(0.1, 0.1, 0.12, 1.0);
                    dither.ramp_high = Vec4::new(0.97, 0.96, 0.92, 1.0);
                }
                if ui.button("Game Boy").clicked() {
                    dither.ramp_low = Vec4::new(0.06, 0.12, 0.05, 1.0);
                    dither.ramp_high = Vec4::new(0.6, 0.75, 0.4, 1.0);
                }
            });
        }
    });
}