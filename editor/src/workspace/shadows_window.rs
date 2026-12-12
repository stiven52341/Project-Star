//! Project > “Shadows…”: the shadows of the project's game (decision
//! 100), which every light follows unless it sets its own.

use eframe::egui;
use star_engine::prelude::ShadowResolution;
use star_script::ProjectShadows;

use crate::texts;

/// The nearest the sun's shadow may reach, in world units.
const MIN_SUN_DISTANCE: f32 = 1.0;
/// The farthest the sun's shadow may reach, in world units: farther
/// spreads its map too thin to show anything.
const MAX_SUN_DISTANCE: f32 = 1000.0;
/// How many world units the sun's distance changes per point dragged.
const SUN_DISTANCE_STEP: f32 = 0.5;

/// Shows the window while `open`, with `shadows`. Returns them changed,
/// once one of them is.
pub(crate) fn show_shadows_window(
    context: &egui::Context,
    open: &mut bool,
    shadows: &ProjectShadows,
) -> Option<ProjectShadows> {
    let mut edited = *shadows;
    egui::Window::new(texts::current().shadows_window())
        .open(open)
        .collapsible(false)
        .resizable(false)
        .show(context, |ui| {
            egui::Grid::new("project_shadows")
                .num_columns(2)
                .show(ui, |ui| edit_shadows(ui, &mut edited));
        });
    (edited != *shadows).then_some(edited)
}

/// The rows of the window, one per setting.
fn edit_shadows(ui: &mut egui::Ui, shadows: &mut ProjectShadows) {
    let texts = texts::current();
    ui.label(texts.lights_casting_shadows())
        .on_hover_text(texts.lights_casting_shadows_hint());
    ui.vertical(|ui| {
        ui.checkbox(&mut shadows.directional, texts.directional_lights());
        ui.checkbox(&mut shadows.spot, texts.spot_lights());
        ui.checkbox(&mut shadows.point, texts.point_lights())
            .on_hover_text(texts.point_shadows_hint());
    });
    ui.end_row();
    ui.label(texts.shadow_resolution())
        .on_hover_text(texts.project_resolution_hint());
    resolution_choice(ui, "project_shadow_resolution", &mut shadows.resolution);
    ui.end_row();
    ui.label(texts.shadow_limit())
        .on_hover_text(texts.shadow_limit_hint());
    resolution_choice(ui, "project_shadow_limit", &mut shadows.max_resolution);
    ui.end_row();
    ui.label(texts.sun_distance())
        .on_hover_text(texts.sun_distance_hint());
    ui.add(
        egui::DragValue::new(&mut shadows.sun_distance)
            .range(MIN_SUN_DISTANCE..=MAX_SUN_DISTANCE)
            .speed(SUN_DISTANCE_STEP),
    );
    ui.end_row();
}

/// A choice of resolution, kept as its texels as `project.toml` writes it.
fn resolution_choice(ui: &mut egui::Ui, id: &str, texels: &mut u32) {
    let texts = texts::current();
    let mut chosen = ShadowResolution::from_texels(*texels).unwrap_or_default();
    egui::ComboBox::from_id_salt(id)
        .selected_text(texts.shadow_resolution_name(chosen))
        .show_ui(ui, |ui| {
            for resolution in ShadowResolution::ALL {
                ui.selectable_value(
                    &mut chosen,
                    resolution,
                    texts.shadow_resolution_name(resolution),
                );
            }
        });
    *texels = chosen.texels();
}
