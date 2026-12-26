//! A small picture, in a corner of the view, of what a camera of the open
//! scene sees: the camera selected, or else the scene's main camera.
//!
//! It is drawn by the view's renderer, with the same textures and meshes,
//! into a target of its own, and shows the scene as the game shows it
//! before its code changes anything: without the editor's grid and marks.

use std::sync::Arc;

use eframe::egui;
use eframe::egui_wgpu;
use star_engine::prelude::{Camera, Color, EngineResult, Frame};
use star_render::interop::{OffscreenRenderer, OffscreenTarget, wgpu};

use super::viewport::to_pixels;
use super::viewport_assets::ViewportAssets;
use star_script::AspectProfile;

use crate::scene_editor::{GameScreen, SceneDocument};
use crate::texts;

/// The longest side of the picture, in points, and the most of the view's
/// width and height it takes.
const PREVIEW_SIDE: f32 = 240.0;
const MOST_OF_VIEW: f32 = 0.4;
/// Space between the picture and the view's right and bottom edges; the
/// bottom one leaves room for the view's hint.
const RIGHT_MARGIN: f32 = 10.0;
const BOTTOM_MARGIN: f32 = 36.0;
/// The camera's name above the picture.
const NAME_SIZE: f32 = 12.0;
const NAME_GAP: f32 = 4.0;
const BORDER_WIDTH: f32 = 1.0;
const FULL_TEXTURE: egui::Rect =
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));

/// The target the camera's view is drawn into, shown by egui.
pub(crate) struct CameraPreview {
    target: OffscreenTarget,
    texture_id: egui::TextureId,
    device: wgpu::Device,
    ui_renderer: Arc<egui::mutex::RwLock<egui_wgpu::Renderer>>,
    frame: Frame,
    /// What was drawn last: the camera's name, or why it could not be.
    shown: Option<Result<String, String>>,
    /// The shape of screen tried on the picture instead of the project's,
    /// if one is: it changes nothing of the project.
    tried_aspect: Option<AspectProfile>,
}

impl CameraPreview {
    /// Prepares a target for `renderer`, shown through egui's renderer.
    pub(crate) fn new(render_state: &egui_wgpu::RenderState, renderer: &OffscreenRenderer) -> Self {
        let target = OffscreenTarget::new(renderer);
        let texture_id = render_state.renderer.write().register_native_texture(
            &render_state.device,
            target.color_view(),
            wgpu::FilterMode::Linear,
        );
        Self {
            target,
            texture_id,
            device: render_state.device.clone(),
            ui_renderer: Arc::clone(&render_state.renderer),
            frame: Frame::new(),
            shown: None,
            tried_aspect: None,
        }
    }

    /// The shape of screen the cameras' views are shown with: the one
    /// tried on the picture, or else the project's, `project`.
    pub(crate) fn shown_aspect(&self, project: AspectProfile) -> AspectProfile {
        self.tried_aspect.unwrap_or(project)
    }

    /// The choice of the shape of screen, above the right of the picture
    /// in `view`, while there is one: the project's, `project`, or another
    /// to try.
    pub(crate) fn show_aspect_choice(
        &mut self,
        ui: &mut egui::Ui,
        view: egui::Rect,
        project: AspectProfile,
    ) {
        if self.shown.is_none() {
            return;
        }
        let picture = preview_rect(view, self.shown_aspect(project).ratio());
        let strip = choice_strip(picture, ui.spacing().interact_size.y);
        let texts = texts::current();
        let project_choice = texts.project_aspect(project);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(strip)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                egui::ComboBox::from_id_salt("camera_preview_aspect")
                    .selected_text(
                        self.tried_aspect.map_or_else(
                            || project_choice.clone(),
                            |tried| tried.name().to_owned(),
                        ),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.tried_aspect, None, project_choice.as_str());
                        for profile in AspectProfile::ALL {
                            ui.selectable_value(
                                &mut self.tried_aspect,
                                Some(profile),
                                texts.aspect_name(profile),
                            );
                        }
                    })
                    .response
                    .on_hover_text(texts.aspect_preview_hint());
            },
        );
    }

    /// Draws what the camera to preview in `scene` sees on `screen`, at
    /// the size the picture has in `view` (with `pixels_per_point`);
    /// nothing if the scene has no camera to preview.
    pub(crate) fn render(
        &mut self,
        renderer: &mut OffscreenRenderer,
        assets: &mut ViewportAssets,
        scene: Option<&SceneDocument>,
        view: egui::Rect,
        screen: GameScreen,
        pixels_per_point: f32,
    ) {
        let Some((scene, (name, camera))) =
            scene.and_then(|scene| Some((scene, scene.preview_camera(screen)?)))
        else {
            self.shown = None;
            return;
        };
        let part = shown_part(preview_rect(view, screen.aspect), screen);
        let size = part.size() * pixels_per_point;
        if self
            .target
            .resize(renderer, to_pixels(size.x), to_pixels(size.y))
        {
            self.ui_renderer
                .write()
                .update_egui_texture_from_wgpu_texture(
                    &self.device,
                    self.target.color_view(),
                    wgpu::FilterMode::Linear,
                    self.texture_id,
                );
        }
        let drawn = self.draw(
            renderer,
            assets,
            scene,
            camera.fitted(screen.fit, part.aspect_ratio()),
        );
        self.shown = Some(
            drawn
                .map(|()| name.to_owned())
                .map_err(|error| error.to_string()),
        );
    }

    fn draw(
        &mut self,
        renderer: &mut OffscreenRenderer,
        assets: &mut ViewportAssets,
        scene: &SceneDocument,
        camera: Camera,
    ) -> EngineResult<()> {
        self.frame.begin(Color::BLACK);
        self.frame.set_camera(camera);
        scene.draw_game_view(&mut assets.with(renderer), &mut self.frame);
        renderer.render_into(&self.target, &self.frame)
    }

    /// Paints the picture last drawn in a corner of `view`, as `screen`
    /// shows it (black bars around it if the game has them), with the
    /// camera's name above it.
    pub(crate) fn paint(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        view: egui::Rect,
        screen: GameScreen,
    ) {
        let Some(shown) = &self.shown else {
            return;
        };
        let rect = preview_rect(view, screen.aspect);
        let visuals = ui.visuals();
        let name = match shown {
            Ok(name) => {
                painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
                painter.image(
                    self.texture_id,
                    shown_part(rect, screen),
                    FULL_TEXTURE,
                    egui::Color32::WHITE,
                );
                name.clone()
            }
            Err(error) => {
                painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
                texts::current().viewport_error(error)
            }
        };
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(BORDER_WIDTH, visuals.widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Outside,
        );
        painter.text(
            rect.left_top() - egui::vec2(0.0, NAME_GAP),
            egui::Align2::LEFT_BOTTOM,
            name,
            egui::FontId::proportional(NAME_SIZE),
            visuals.strong_text_color(),
        );
    }
}

impl Drop for CameraPreview {
    fn drop(&mut self) {
        self.ui_renderer.write().free_texture(&self.texture_id);
    }
}

/// Where the picture goes in `view`: in its bottom-right corner, `aspect`
/// wide for its height, as the game's screen.
fn preview_rect(view: egui::Rect, aspect: f32) -> egui::Rect {
    let longest = PREVIEW_SIDE
        .min(view.width() * MOST_OF_VIEW)
        .min(view.height() * MOST_OF_VIEW * aspect.max(1.0));
    let size = if aspect >= 1.0 {
        egui::vec2(longest, longest / aspect)
    } else {
        egui::vec2(longest * aspect, longest)
    };
    let bottom_right = view.right_bottom() - egui::vec2(RIGHT_MARGIN, BOTTOM_MARGIN);
    egui::Rect::from_min_size(bottom_right - size, size)
}

/// The part of `picture` the game's view is shown in on `screen`: all of
/// it, or with bars the largest part of the game's shape in its middle.
fn shown_part(picture: egui::Rect, screen: GameScreen) -> egui::Rect {
    let area = screen.fit.shown_area(picture.width(), picture.height());
    egui::Rect::from_min_size(
        picture.min + egui::vec2(area.x, area.y),
        egui::vec2(area.width, area.height),
    )
}

/// Where the choice of the shape of screen goes: a strip `height` tall
/// just above `picture`, as wide as it, beside the camera's name.
fn choice_strip(picture: egui::Rect, height: f32) -> egui::Rect {
    egui::Rect::from_min_max(
        picture.left_top() - egui::vec2(0.0, NAME_GAP + height),
        picture.right_top() - egui::vec2(0.0, NAME_GAP),
    )
}

#[cfg(test)]
mod tests {
    use star_engine::prelude::{FitMode, ScreenFit};

    use super::*;

    const WIDE: f32 = 16.0 / 9.0;

    #[test]
    fn pictures_of_games_with_bars_show_the_game_s_shape_in_the_middle() {
        let picture = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(160.0, 120.0));
        let bars = GameScreen {
            aspect: 4.0 / 3.0,
            fit: ScreenFit::new(FitMode::Bars, (16, 9)),
        };
        let kept = GameScreen {
            fit: ScreenFit::new(FitMode::Expand, (16, 9)),
            ..bars
        };

        let part = shown_part(picture, bars);

        assert_eq!(
            part,
            egui::Rect::from_min_size(egui::pos2(100.0, 65.0), egui::vec2(160.0, 90.0))
        );
        assert_eq!(shown_part(picture, kept), picture);
    }

    #[test]
    fn the_choice_of_shape_sits_just_above_the_picture() {
        let picture = egui::Rect::from_min_max(egui::pos2(500.0, 300.0), egui::pos2(740.0, 435.0));

        let strip = choice_strip(picture, 20.0);

        assert_eq!(strip.bottom(), 300.0 - NAME_GAP);
        assert_eq!(strip.height(), 20.0);
        assert_eq!((strip.left(), strip.right()), (500.0, 740.0));
    }

    #[test]
    fn previews_sit_in_the_corner_with_the_game_s_shape() {
        let view = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 600.0));

        let rect = preview_rect(view, WIDE);

        assert_eq!(rect.right_bottom(), egui::pos2(990.0, 564.0));
        assert!((rect.width() - PREVIEW_SIDE).abs() < f32::EPSILON);
        assert!((rect.aspect_ratio() - WIDE).abs() < 1e-4);
    }

    #[test]
    fn upright_games_get_upright_previews_as_tall_as_wide_ones_are_wide() {
        let view = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 800.0));

        let rect = preview_rect(view, 9.0 / 16.0);

        assert!((rect.height() - PREVIEW_SIDE).abs() < 1e-4);
        assert!((rect.aspect_ratio() - 9.0 / 16.0).abs() < 1e-4);
    }

    #[test]
    fn small_views_get_smaller_previews() {
        let narrow = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 600.0));
        let low = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 300.0));

        assert!((preview_rect(narrow, WIDE).width() - 120.0).abs() < 1e-4);
        assert!((preview_rect(low, 9.0 / 16.0).height() - 120.0).abs() < 1e-4);
    }
}
