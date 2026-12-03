//! “Edit region…” in a sprite's inspector (decision 88, parts A3 and B2d):
//! a window with the sprite's image, zoomed and moved like a canvas, where
//! the part of it the sprite shows is dragged as a rectangle, snapped to
//! whole pixels or to cells of a grid, or one of the image's slices is
//! clicked (or chosen in its list) for the sprite to follow. A slice wins
//! over a region, so choosing a region by hand leaves the slice. The
//! sprite follows the window while it is open, so the scene shows the
//! result; “Cancel” puts back the region and slice it had when it opened.

use std::path::Path;

use eframe::egui::{self, Color32, Rect, Stroke};
use star_engine::star_assets::{AssetFolder, AssetPath};
use star_engine::star_render::{PixelRegion, SpriteSheet};
use star_engine::star_scene::{ImageSettings, ImageSlice, SpriteOutline};

use super::properties::region_rows;
use crate::image_canvas::{
    CanvasFrame, ImageCanvas, Snapping, image_size, pixel_under_pointer_label, region_between,
    slice_at,
};
use crate::image_texture::load_image_texture;
use crate::style::{ERROR_COLOR, PROPERTY_SPACING};
use crate::texts;

/// The width of the window's contents, in points.
const WINDOW_WIDTH: f32 = 720.0;
/// The height of the image's canvas, in points.
const CANVAS_HEIGHT: f32 = 440.0;
const OUTSIDE_SHADE: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 140);
const REGION_STROKE: Stroke = Stroke {
    width: 2.0,
    color: Color32::from_rgb(255, 210, 80),
};
const SLICE_STROKE: Stroke = Stroke {
    width: 1.0,
    color: Color32::from_rgb(120, 200, 255),
};

/// The window while it is open, kept in egui's memory between frames.
#[derive(Clone)]
struct RegionWindow {
    /// The image the window was opened for.
    texture: AssetPath,
    /// The image, if it could be loaded.
    image: Option<egui::TextureHandle>,
    /// The region the sprite had when the window opened, for “Cancel”.
    original: Option<PixelRegion>,
    /// The slice the sprite named when the window opened, for “Cancel”.
    original_slice: Option<String>,
    /// The image's slices, read when the window opened.
    slices: Vec<ImageSlice>,
    canvas: ImageCanvas,
    snapping: Snapping,
    /// The corner where the drag drawing a region began, in pixels.
    drag_from: Option<[u32; 2]>,
}

/// What the buttons of the window asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Closing {
    Stay,
    /// Keep the region and close.
    Done,
    /// Put back the original region and close.
    Cancel,
}

/// The row of a sprite's inspector with “Edit region…”, and its window
/// while it is open. Images of the engine (`@square`) have no pixels to
/// choose from. Returns whether the region changed.
pub(super) fn region_window_row(
    ui: &mut egui::Ui,
    sprite: &mut SpriteOutline,
    assets: &Path,
) -> bool {
    let texts = texts::current();
    ui.label("");
    let has_pixels = sprite.texture.builtin_image().is_none();
    let button = ui
        .add_enabled(has_pixels, egui::Button::new(texts.edit_region()))
        .on_hover_text(texts.edit_region_hint());
    ui.end_row();
    if button.clicked() {
        open(ui.ctx(), sprite, assets);
    }
    show(ui.ctx(), sprite)
}

fn window_id() -> egui::Id {
    egui::Id::unique("sprite_region_window")
}

/// Opens the window for `sprite`, loading its image.
fn open(ctx: &egui::Context, sprite: &SpriteOutline, assets: &Path) {
    let image = load_image_texture(assets, &sprite.texture, ctx);
    let cell = image
        .as_ref()
        .map_or([1, 1], |image| sheet_cell(image_size(image), sprite.sheet));
    let window = RegionWindow {
        texture: sprite.texture.clone(),
        image,
        original: sprite.region,
        original_slice: sprite.slice.clone(),
        slices: slices_of(&sprite.texture, assets),
        canvas: ImageCanvas::default(),
        snapping: Snapping::to_pixels(cell),
        drag_from: None,
    };
    ctx.data_mut(|data| data.insert_temp(window_id(), window));
}

/// Shows the window, if it is open for the image `sprite` shows. Returns
/// whether the region changed.
fn show(ctx: &egui::Context, sprite: &mut SpriteOutline) -> bool {
    let Some(mut window) = ctx.data(|data| data.get_temp::<RegionWindow>(window_id())) else {
        return false;
    };
    if window.texture != sprite.texture {
        ctx.data_mut(|data| data.remove::<RegionWindow>(window_id()));
        return false;
    }
    let mut changed = false;
    let mut closing = Closing::Stay;
    let modal = egui::Modal::new(window_id()).show(ctx, |ui| {
        ui.set_width(WINDOW_WIDTH);
        ui.strong(texts::current().region_window_title(sprite.texture.as_str()));
        ui.label(texts::current().region_window_hint());
        changed |= window_contents(ui, &mut window, sprite);
        ui.separator();
        closing = closing_buttons(ui);
    });
    if closing == Closing::Cancel
        && (sprite.region != window.original || sprite.slice != window.original_slice)
    {
        sprite.region = window.original;
        sprite.slice.clone_from(&window.original_slice);
        changed = true;
    }
    let closed = closing != Closing::Stay || modal.should_close();
    ctx.data_mut(|data| {
        if closed {
            data.remove::<RegionWindow>(window_id());
        } else {
            data.insert_temp(window_id(), window);
        }
    });
    changed
}

/// The image to drag on and the settings below it.
fn window_contents(
    ui: &mut egui::Ui,
    window: &mut RegionWindow,
    sprite: &mut SpriteOutline,
) -> bool {
    let Some(image) = window.image.clone() else {
        ui.colored_label(ERROR_COLOR, texts::current().image_not_loaded());
        return false;
    };
    let changed = canvas(ui, window, sprite, &image);
    changed | settings(ui, window, sprite, image_size(&image))
}

/// The snapping, the slice chosen, the region in numbers and “Whole
/// image”.
fn settings(
    ui: &mut egui::Ui,
    window: &mut RegionWindow,
    sprite: &mut SpriteOutline,
    image: [u32; 2],
) -> bool {
    let texts = texts::current();
    window.snapping.show_row(ui, image);
    let mut changed = egui::Grid::new("sprite_region_numbers")
        .num_columns(2)
        .spacing(PROPERTY_SPACING)
        .show(ui, |ui| {
            let mut changed = slice_choice_row(ui, &window.slices, &mut sprite.slice);
            let mut region = sprite.region;
            if region_rows(ui, &mut region) {
                changed |= choose_region(sprite, region);
            }
            changed
        })
        .inner;
    if ui.button(texts.whole_image()).clicked() {
        changed |= choose_region(sprite, None);
    }
    changed
}

/// The slice the sprite follows, chosen among the image's `slices`.
/// Returns whether it changed.
fn slice_choice_row(ui: &mut egui::Ui, slices: &[ImageSlice], chosen: &mut Option<String>) -> bool {
    let texts = texts::current();
    ui.label(texts.slice()).on_hover_text(texts.slice_hint());
    let before = chosen.clone();
    let shown = chosen.as_deref().unwrap_or(texts.no_slice()).to_owned();
    egui::ComboBox::from_id_salt("region_window_slice")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            ui.selectable_value(chosen, None, texts.no_slice());
            for slice in slices {
                ui.selectable_value(chosen, Some(slice.name.clone()), &slice.name);
            }
        });
    ui.end_row();
    *chosen != before
}

/// The slices of the image at `texture` of the `assets` folder; none if
/// its settings cannot be read, which is logged.
fn slices_of(texture: &AssetPath, assets: &Path) -> Vec<ImageSlice> {
    ImageSettings::read(&AssetFolder::new(assets), texture)
        .inspect_err(|error| log::warn!("{error}"))
        .map(|settings| settings.slices)
        .unwrap_or_default()
}

/// Gives `sprite` the region `region`, chosen by hand, which leaves the
/// slice it named. Returns whether either changed.
fn choose_region(sprite: &mut SpriteOutline, region: Option<PixelRegion>) -> bool {
    let changed = sprite.region != region || sprite.slice.is_some();
    sprite.region = region;
    sprite.slice = None;
    changed
}

/// Has `sprite` follow the slice called `name`. Returns whether it
/// changed.
fn choose_slice(sprite: &mut SpriteOutline, name: &str) -> bool {
    let changed = sprite.slice.as_deref() != Some(name);
    sprite.slice = Some(name.to_owned());
    changed
}

/// The part of the image the sprite shows: the slice it names, if the
/// image has it, or else its region (`None` for the whole image).
fn shown_part(sprite: &SpriteOutline, slices: &[ImageSlice]) -> Option<PixelRegion> {
    let named = sprite
        .slice
        .as_deref()
        .and_then(|name| slices.iter().find(|slice| slice.name == name));
    named.map_or(sprite.region, |slice| Some(slice.region))
}

fn closing_buttons(ui: &mut egui::Ui) -> Closing {
    let texts = texts::current();
    ui.horizontal(|ui| {
        if ui.button(texts.done()).clicked() {
            Closing::Done
        } else if ui.button(texts.cancel).clicked() {
            Closing::Cancel
        } else {
            Closing::Stay
        }
    })
    .inner
}

/// The image, zoomed and moved by the view, where a region is dragged.
/// Returns whether the region changed.
fn canvas(
    ui: &mut egui::Ui,
    window: &mut RegionWindow,
    sprite: &mut SpriteOutline,
    image: &egui::TextureHandle,
) -> bool {
    let frame = window.canvas.show(ui, image, CANVAS_HEIGHT);
    let mut changed = drag_region(window, sprite, &frame);
    let clicked = frame
        .clicked_point()
        .and_then(|point| slice_at(&window.slices, point))
        .and_then(|index| window.slices.get(index));
    if let Some(slice) = clicked {
        changed |= choose_slice(sprite, &slice.name);
    }
    paint_region(ui, window, shown_part(sprite, &window.slices), &frame);
    pixel_under_pointer_label(ui, &frame);
    changed
}

/// Draws the region with the primary button: from where the drag began to
/// the pointer, both snapped. Returns whether the region changed.
fn drag_region(window: &mut RegionWindow, sprite: &mut SpriteOutline, frame: &CanvasFrame) -> bool {
    let step = window.snapping.step();
    let response = &frame.response;
    if response.drag_started_by(egui::PointerButton::Primary) {
        window.drag_from = response
            .interact_pointer_pos()
            .map(|point| frame.snapped(point, step));
    }
    if response.drag_stopped() {
        window.drag_from = None;
    }
    let dragged = response
        .dragged_by(egui::PointerButton::Primary)
        .then(|| window.drag_from.zip(response.interact_pointer_pos()))
        .flatten()
        .and_then(|(from, point)| region_between(from, frame.snapped(point, step)));
    dragged.is_some_and(|region| choose_region(sprite, Some(region)))
}

/// The cells' grid when snapping to them, the image's slices with their
/// names, and the part shown over the image, with the rest of it shaded.
fn paint_region(
    ui: &egui::Ui,
    window: &RegionWindow,
    region: Option<PixelRegion>,
    frame: &CanvasFrame,
) {
    let painter = frame.painter(ui);
    window.snapping.paint_cells(frame, &painter);
    let image_rect = frame.image_on_screen();
    let shown = region.map_or(image_rect, |region| frame.region_on_screen(region));
    paint_outside(&painter, image_rect, shown);
    for slice in &window.slices {
        let rect = frame.region_on_screen(slice.region);
        painter.rect_stroke(rect, 0.0, SLICE_STROKE, egui::StrokeKind::Inside);
        frame.paint_name(&painter, slice.region, &slice.name);
    }
    painter.rect_stroke(shown, 0.0, REGION_STROKE, egui::StrokeKind::Outside);
}

/// Shades the parts of `image` outside `shown`.
fn paint_outside(painter: &egui::Painter, image: Rect, shown: Rect) {
    let shown = shown.intersect(image);
    let sides = [
        Rect::from_x_y_ranges(image.x_range(), image.top()..=shown.top()),
        Rect::from_x_y_ranges(image.x_range(), shown.bottom()..=image.bottom()),
        Rect::from_x_y_ranges(image.left()..=shown.left(), shown.y_range()),
        Rect::from_x_y_ranges(shown.right()..=image.right(), shown.y_range()),
    ];
    for side in sides.into_iter().filter(Rect::is_positive) {
        painter.rect_filled(side, 0.0, OUTSIDE_SHADE);
    }
}

/// The size of the cells of `sheet` when it cuts a whole image of `image`
/// pixels: where snapping to cells starts.
fn sheet_cell(image: [u32; 2], sheet: SpriteSheet) -> [u32; 2] {
    let side = |pixels: u32, cells: u16| (pixels / u32::from(cells.max(1))).max(1);
    [
        side(image[0], sheet.columns()),
        side(image[1], sheet.rows()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use star_engine::prelude::Vec2;

    use super::super::components::sprite_of;

    fn coins() -> SpriteOutline {
        sprite_of(AssetPath::new("coins.png").unwrap(), Vec2::ONE)
    }

    fn slices() -> Vec<ImageSlice> {
        vec![ImageSlice::new("gold", PixelRegion::new(8, 0, 8, 8))]
    }

    #[test]
    fn sprites_show_the_slice_they_name_over_their_region() {
        let mut sprite = coins();
        sprite.region = Some(PixelRegion::new(0, 0, 4, 4));
        assert_eq!(shown_part(&sprite, &slices()), sprite.region);

        assert!(choose_slice(&mut sprite, "gold"));
        assert!(!choose_slice(&mut sprite, "gold"));
        assert_eq!(
            shown_part(&sprite, &slices()),
            Some(PixelRegion::new(8, 0, 8, 8))
        );
    }

    #[test]
    fn slices_the_image_lost_leave_the_region_shown() {
        let mut sprite = coins();
        sprite.slice = Some("silver".to_owned());

        assert_eq!(shown_part(&sprite, &slices()), None);
    }

    #[test]
    fn regions_chosen_by_hand_leave_the_slice() {
        let mut sprite = coins();
        sprite.slice = Some("gold".to_owned());
        let region = Some(PixelRegion::new(0, 0, 4, 4));

        assert!(choose_region(&mut sprite, region));
        assert_eq!(sprite.region, region);
        assert_eq!(sprite.slice, None);
        assert!(!choose_region(&mut sprite, region));
        assert!(choose_region(&mut sprite, None));
    }

    #[test]
    fn the_cells_start_as_the_sheets() {
        let image = [64, 32];

        assert_eq!(sheet_cell(image, SpriteSheet::new(4, 2, 0)), [16, 16]);
        assert_eq!(sheet_cell(image, SpriteSheet::SINGLE), image);
        assert_eq!(sheet_cell([2, 2], SpriteSheet::new(8, 8, 0)), [1, 1]);
    }
}
