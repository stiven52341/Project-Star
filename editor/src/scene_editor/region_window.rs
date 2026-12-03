//! “Edit region…” in a sprite's inspector (decision 88, part A3): a window
//! with the sprite's image, zoomed and moved like a canvas, where the part
//! of it the sprite shows is dragged as a rectangle, snapped to whole
//! pixels or to cells of a grid. The sprite follows the rectangle while it
//! is dragged, so the scene shows the result; “Cancel” puts back the region
//! it had when the window opened.

use std::path::Path;

use eframe::egui::{self, Color32, Rect, Stroke};
use star_engine::star_assets::AssetPath;
use star_engine::star_render::{PixelRegion, SpriteSheet};
use star_engine::star_scene::SpriteOutline;

use super::properties::region_rows;
use crate::image_canvas::{
    CanvasFrame, ImageCanvas, image_size, pixel_under_pointer_label, region_between,
};
use crate::image_texture::load_image_texture;
use crate::style::{ERROR_COLOR, PROPERTY_SPACING};
use crate::texts;

/// The width of the window's contents, in points.
const WINDOW_WIDTH: f32 = 720.0;
/// The height of the image's canvas, in points.
const CANVAS_HEIGHT: f32 = 440.0;
const CELL_GRID_COLOR: Color32 = Color32::from_rgba_premultiplied(120, 180, 255, 110);
const OUTSIDE_SHADE: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 140);
const REGION_STROKE: Stroke = Stroke {
    width: 2.0,
    color: Color32::from_rgb(255, 210, 80),
};

/// How the corners of a dragged region are snapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Snap {
    /// To the edges of whole pixels.
    Pixels,
    /// To the edges of the cells of a grid.
    Cells,
}

/// The window while it is open, kept in egui's memory between frames.
#[derive(Clone)]
struct RegionWindow {
    /// The image the window was opened for.
    texture: AssetPath,
    /// The image, if it could be loaded.
    image: Option<egui::TextureHandle>,
    /// The region the sprite had when the window opened, for “Cancel”.
    original: Option<PixelRegion>,
    canvas: ImageCanvas,
    snap: Snap,
    /// Width and height of the grid's cells, in pixels.
    cell: [u32; 2],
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
        canvas: ImageCanvas::default(),
        snap: Snap::Pixels,
        cell,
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
    if closing == Closing::Cancel && sprite.region != window.original {
        sprite.region = window.original;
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

/// The snapping, the region in numbers and “Whole image”.
fn settings(
    ui: &mut egui::Ui,
    window: &mut RegionWindow,
    sprite: &mut SpriteOutline,
    image: [u32; 2],
) -> bool {
    let texts = texts::current();
    ui.horizontal(|ui| {
        ui.label(texts.snap_to());
        ui.radio_value(&mut window.snap, Snap::Pixels, texts.snap_pixels());
        ui.radio_value(&mut window.snap, Snap::Cells, texts.snap_cells());
        if window.snap == Snap::Cells {
            ui.label(texts.cell_size());
            for (side, limit) in window.cell.iter_mut().zip(image) {
                ui.add(egui::DragValue::new(side).range(1..=limit.max(1)));
            }
        }
    });
    let mut changed = egui::Grid::new("sprite_region_numbers")
        .num_columns(2)
        .spacing(PROPERTY_SPACING)
        .show(ui, |ui| region_rows(ui, &mut sprite.region))
        .inner;
    if ui.button(texts.whole_image()).clicked() && sprite.region.is_some() {
        sprite.region = None;
        changed = true;
    }
    changed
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
    let changed = drag_region(window, sprite, &frame);
    paint_region(ui, window, sprite.region, &frame);
    pixel_under_pointer_label(ui, &frame);
    changed
}

/// Draws the region with the primary button: from where the drag began to
/// the pointer, both snapped. Returns whether the region changed.
fn drag_region(window: &mut RegionWindow, sprite: &mut SpriteOutline, frame: &CanvasFrame) -> bool {
    let step = match window.snap {
        Snap::Pixels => [1, 1],
        Snap::Cells => window.cell,
    };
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
    match dragged {
        Some(region) if sprite.region != Some(region) => {
            sprite.region = Some(region);
            true
        }
        _ => false,
    }
}

/// The cells' grid when snapping to them, and the region over the image,
/// with the rest of the image shaded.
fn paint_region(
    ui: &egui::Ui,
    window: &RegionWindow,
    region: Option<PixelRegion>,
    frame: &CanvasFrame,
) {
    let painter = frame.painter(ui);
    if window.snap == Snap::Cells {
        frame.paint_grid(&painter, window.cell, CELL_GRID_COLOR);
    }
    let image_rect = frame.image_on_screen();
    let shown = region.map_or(image_rect, |region| frame.region_on_screen(region));
    paint_outside(&painter, image_rect, shown);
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

    #[test]
    fn the_cells_start_as_the_sheets() {
        let image = [64, 32];

        assert_eq!(sheet_cell(image, SpriteSheet::new(4, 2, 0)), [16, 16]);
        assert_eq!(sheet_cell(image, SpriteSheet::SINGLE), image);
        assert_eq!(sheet_cell([2, 2], SpriteSheet::new(8, 8, 0)), [1, 1]);
    }
}
