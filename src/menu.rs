//! Aquarium control panel: a dark glass panel of collapsible sections,
//! toggled with M. Styled once, then left alone.

use bevy::prelude::*;
use bevy_egui::egui;
use bevy_egui::EguiContexts;
use rand::Rng;

use crate::dither::{DitherSettings, OBRA_RAMP_HIGH, OBRA_RAMP_LOW};
use crate::explore::{UiState, WorldMode};
use crate::scenery;
use crate::sim::{CameraRig, SimSettings, ZOOM_RANGE};
use crate::terrain;

/// Key that shows and hides the panel.
const TOGGLE_KEY: KeyCode = KeyCode::KeyM;

/// Deep-water indigo for the panel glass.
const PANEL_FILL: [u8; 4] = [11, 17, 28, 242];
/// Teal accent for slider grabs and selection.
const ACCENT: [u8; 3] = [64, 148, 156];
/// Panel corner radius in points.
const PANEL_RADIUS: u8 = 14;

pub fn dev_menu(
    mut contexts: EguiContexts,
    mut settings: ResMut<SimSettings>,
    mut rig: ResMut<CameraRig>,
    terrain: Option<ResMut<terrain::Terrain>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    planted: Query<Entity, With<scenery::Planted>>,
    mut cameras: Query<&mut DitherSettings>,
    mut mode: ResMut<WorldMode>,
    mut ui_state: ResMut<UiState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut open: Local<bool>,
    mut styled: Local<bool>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    // Restyle once; the theme persists in the egui context.
    if !*styled {
        style(ctx);
        *styled = true;
    }
    if keys.just_pressed(TOGGLE_KEY) {
        *open = !*open;
    }
    ui_state.menu_open = *open;
    if !*open {
        hint(ctx);
        return;
    }

    egui::Area::new(egui::Id::new("panel"))
        .anchor(egui::Align2::LEFT_TOP, [24.0, 24.0])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgba_unmultiplied(
                    PANEL_FILL[0],
                    PANEL_FILL[1],
                    PANEL_FILL[2],
                    PANEL_FILL[3],
                ))
                .corner_radius(PANEL_RADIUS)
                .inner_margin(16)
                .shadow(egui::Shadow {
                    offset: [0, 6],
                    blur: 24,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(140),
                })
                .show(ui, |ui| {
                    ui.set_width(280.0);
                    section(ui, "World", true, |ui| {
                        if ui.radio_value(&mut mode.explore, false, "Aquarium").changed() {
                            mode.dirty = true;
                        }
                        if ui.radio_value(&mut mode.explore, true, "Explore").changed() {
                            mode.dirty = true;
                        }
                        if ui.button("New world").clicked() {
                            mode.seed = rand::rng().random();
                            // The fixed tank ignores the seed; only the
                            // streamed ocean needs a rebuild.
                            if mode.explore {
                                mode.dirty = true;
                            }
                        }
                        if mode.explore {
                            ui.label(
                                egui::RichText::new("WASD swim · Space rise · Shift sink")
                                    .small()
                                    .color(egui::Color32::from_gray(140)),
                            );
                        }
                    });
                    // Tank-only panels; the open ocean has no sliders yet.
                    let explore = mode.explore;
                    if !explore {
                    section(ui, "School", true, |ui| {
                        ui.add(
                            egui::Slider::new(&mut settings.flock_size, 10..=1200)
                                .text("flock size"),
                        );
                        // Cross-bound the speed sliders so min never exceeds max.
                        let min = settings.min_speed;
                        ui.add(
                            egui::Slider::new(&mut settings.max_speed, min..=120.0)
                                .text("max speed"),
                        );
                        let max = settings.max_speed;
                        ui.add(
                            egui::Slider::new(&mut settings.min_speed, 0.0..=max)
                                .text("min speed"),
                        );
                        ui.add(
                            egui::Slider::new(&mut settings.perception, 2.0..=60.0)
                                .text("perception"),
                        );
                        ui.add(egui::Slider::new(&mut settings.cohesion, 0.0..=3.0).text("cohesion"));
                        ui.add(
                            egui::Slider::new(&mut settings.alignment, 0.0..=3.0)
                                .text("alignment"),
                        );
                        ui.add(
                            egui::Slider::new(&mut settings.separation, 0.0..=4.0)
                                .text("separation"),
                        );
                        ui.add(
                            egui::Slider::new(&mut settings.colour_match, 0.0..=180.0)
                                .text("colour match"),
                        );
                        ui.add(
                            egui::Slider::new(&mut settings.time_scale, 0.1..=3.0)
                                .text("time scale"),
                        );
                    });
                    section(ui, "Camera", false, |ui| {
                        ui.add(egui::Slider::new(&mut rig.distance, ZOOM_RANGE).text("orbit dist"));
                        ui.add(egui::Slider::new(&mut rig.stiffness, 2.0..=30.0).text("cam follow"));
                        ui.add(
                            egui::Slider::new(&mut rig.orbit_speed, 0.0..=0.2)
                                .text("orbit speed"),
                        );
                    });
                    section(ui, "Water", false, |ui| {
                        ui.add(
                            egui::Slider::new(&mut settings.wind_strength, 0.0..=20.0)
                                .text("current"),
                        );
                        ui.add(
                            egui::Slider::new(&mut settings.wind_yaw, 0.0..=360.0)
                                .text("current dir"),
                        );
                    });
                    section(ui, "Life", false, |ui| {
                        ui.add(
                            egui::Slider::new(&mut settings.jelly_count, 0..=80)
                                .text("jellyfish"),
                        );
                        ui.add(
                            egui::Slider::new(&mut settings.krill_count, 0..=2000)
                                .text("krill"),
                        );
                    });
                    }
                    // Terrain exists only while the aquarium is built.
                    if let Some(mut terrain) = terrain {
                    section(ui, "Terrain", false, |ui| {
                        if ui.checkbox(&mut terrain.carve_caves, "caves").changed() {
                            terrain.regenerate(&mut meshes);
                        }
                        if ui.button("New caves").clicked() {
                            terrain.new_caves(&mut meshes);
                        }
                        if ui.button("Refresh scene").clicked() {
                            // Drop the old planting, reroll the bed,
                            // regrow everything on the new surface.
                            for entity in &planted {
                                commands.entity(entity).despawn();
                            }
                            terrain.reroll(&mut meshes);
                            scenery::plant_bed(&mut commands, &mut meshes, &mut materials, &terrain);
                        }
                    });
                    }
                    section(ui, "Look", false, |ui| {
                        for mut dither in &mut cameras {
                            // enabled is f32 for the shader uniform; checkbox wants bool.
                            let mut dither_on = dither.enabled > 0.5;
                            if ui.checkbox(&mut dither_on, "dither").changed() {
                                dither.enabled = if dither_on { 1.0 } else { 0.0 };
                            }
                            ui.add(egui::Slider::new(&mut dither.levels, 2.0..=8.0).text("levels"));
                            ui.add(
                                egui::Slider::new(&mut dither.dither_amount, 0.0..=2.0)
                                    .text("dither"),
                            );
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
                });
        });
}

/// Collapsible panel section with a bold title.
fn section(ui: &mut egui::Ui, title: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(egui::RichText::new(title).strong())
        .default_open(open)
        .show(ui, body);
}

/// Faint corner hint while the panel is hidden.
fn hint(ctx: &egui::Context) {
    egui::Area::new(egui::Id::new("menu-hint"))
        .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -12.0])
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new("M · menu")
                    .color(egui::Color32::from_gray(105)),
            );
        });
}

/// One-time egui restyle: indigo glass, teal accents, roomier type.
fn style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (egui::TextStyle::Heading, egui::FontId::proportional(18.0)),
            (egui::TextStyle::Body, egui::FontId::proportional(15.0)),
            (egui::TextStyle::Button, egui::FontId::proportional(15.0)),
            (egui::TextStyle::Small, egui::FontId::proportional(13.0)),
            (egui::TextStyle::Monospace, egui::FontId::monospace(14.0)),
        ]
        .into();

        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.slider_width = 170.0;
        style.spacing.indent = 18.0;

        let v = &mut style.visuals;
        v.panel_fill = egui::Color32::from_rgba_unmultiplied(
            PANEL_FILL[0],
            PANEL_FILL[1],
            PANEL_FILL[2],
            PANEL_FILL[3],
        );
        v.window_fill = v.panel_fill;
        v.extreme_bg_color = egui::Color32::from_rgb(7, 11, 19);
        v.faint_bg_color = egui::Color32::from_rgb(20, 28, 42);
        v.hyperlink_color = egui::Color32::from_rgb(120, 195, 205);
        v.selection.bg_fill = egui::Color32::from_rgb(ACCENT[0], ACCENT[1], ACCENT[2]);
        v.selection.stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(110, 195, 205));

        // Round every widget frame; fill states keep the glass mood.
        for widget in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(8);
        }
        v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(24, 32, 46);
        v.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(28, 38, 54);
        v.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(38, 52, 72);
        v.widgets.active.weak_bg_fill = egui::Color32::from_rgb(48, 66, 90);
    });
}