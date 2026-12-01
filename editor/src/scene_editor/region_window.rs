//! “Edit region…” in a sprite's inspector (decision 88, part A3): a window
//! with the sprite's image, zoomed and moved like a canvas, where the part
//! of it the sprite shows is dragged as a rectangle, snapped to whole
//! pixels or to cells of a grid. The sprite follows the rectangle while it
//! is dragged, so the scene shows the result; “Cancel” puts back the region
//! it had when the window opened.

use std::path::Path;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use star_engine::star_assets::AssetPath;
use star_engine::star_render::{PixelRegion, SpriteSheet};
use star_engine::star_scene::SpriteOutline;

use super::properties::region_rows;
use crate::canvas_view::{CanvasView, scroll_view};
use crate::image_texture::load_image_texture;
use crate::style::{ERROR_COLOR, PROPERTY_SPACING};
use crate::texts;

/// The farthest the image gets: a big sheet still fits the window.
const MIN_ZOOM: f32 = 0.1;
/// The closest the image gets: a pixel as big as a thumb.
const MAX_ZOOM: f32 = 64.0;
/// From this zoom on, every pixel is outlined, so snapping can be seen.
const PIXEL_GRID_MIN_ZOOM: f32 = 8.0;
/// Grid lines closer than this, in points, are not drawn: they would
/// cover the image.
const MIN_GRID_SPACING: f32 = 4.0;
/// The width of the window's contents, in points.
const WINDOW_WIDTH: f32 = 720.0;
/// The height of the image's canvas, in points.
const CANVAS_HEIGHT: f32 = 440.0;
const CANVAS_BACKGROUND: Color32 = Color32::from_gray(30);
const IMAGE_BORDER: Stroke = Stroke {
    width: 1.0,
    color: Color32::from_gray(120),
};
const PIXEL_GRID_COLOR: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 24);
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
    view: CanvasView,
    /// Whether the view was fit to the image yet: it needs the canvas.
    fitted: bool,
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
        view: CanvasView::with_zoom_limits(MIN_ZOOM, MAX_ZOOM),
        fitted: false,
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
    let size = image_size(image);
    let (space, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), CANVAS_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let origin = space.min;
    let image_rect = Rect::from_min_size(Pos2::ZERO, pixels_vec(size));
    if !window.fitted {
        window.view.show_all(image_rect, space.size());
        window.fitted = true;
    }
    scroll_view(ui, &mut window.view, &response, origin);
    if response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary)
    {
        window.view.pan_by(response.drag_delta());
    }
    let changed = drag_region(window, sprite, &response, origin, size);
    paint(ui, window, sprite.region, space, image, size);
    if let Some(pixel) = response
        .hover_pos()
        .and_then(|point| pixel_at(window.view.to_graph(origin, point), size))
    {
        ui.label(texts::current().pixel_under_pointer(pixel[0], pixel[1]));
    } else {
        ui.label("");
    }
    changed
}

/// Draws the region with the primary button: from where the drag began to
/// the pointer, both snapped. Returns whether the region changed.
fn drag_region(
    window: &mut RegionWindow,
    sprite: &mut SpriteOutline,
    response: &egui::Response,
    origin: Pos2,
    image: [u32; 2],
) -> bool {
    let step = match window.snap {
        Snap::Pixels => [1, 1],
        Snap::Cells => window.cell,
    };
    let snapped = |point: Pos2| snap_point(window.view.to_graph(origin, point), step, image);
    if response.drag_started_by(egui::PointerButton::Primary) {
        window.drag_from = response.interact_pointer_pos().map(snapped);
    }
    if response.drag_stopped() {
        window.drag_from = None;
    }
    let dragged = response
        .dragged_by(egui::PointerButton::Primary)
        .then(|| window.drag_from.zip(response.interact_pointer_pos()))
        .flatten()
        .and_then(|(from, point)| region_between(from, snapped(point)));
    match dragged {
        Some(region) if sprite.region != Some(region) => {
            sprite.region = Some(region);
            true
        }
        _ => false,
    }
}

/// The background, the image, its grids, and the region over it, with
/// the rest of the image shaded.
fn paint(
    ui: &egui::Ui,
    window: &RegionWindow,
    region: Option<PixelRegion>,
    space: Rect,
    image: &egui::TextureHandle,
    size: [u32; 2],
) {
    let painter = ui.painter_at(space);
    let view = window.view;
    let on_screen = |rect: Rect| view.rect_to_screen(space.min, rect);
    let image_rect = on_screen(Rect::from_min_size(Pos2::ZERO, pixels_vec(size)));
    painter.rect_filled(space, 0.0, CANVAS_BACKGROUND);
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    painter.image(image.id(), image_rect, whole, Color32::WHITE);
    if view.zoom() >= PIXEL_GRID_MIN_ZOOM {
        paint_grid(&painter, image_rect, view.zoom(), [1, 1], PIXEL_GRID_COLOR);
    }
    if window.snap == Snap::Cells {
        paint_grid(
            &painter,
            image_rect,
            view.zoom(),
            window.cell,
            CELL_GRID_COLOR,
        );
    }
    painter.rect_stroke(image_rect, 0.0, IMAGE_BORDER, egui::StrokeKind::Outside);
    let shown = region.map_or(image_rect, |region| on_screen(region_rect(region)));
    paint_outside(&painter, image_rect, shown);
    painter.rect_stroke(shown, 0.0, REGION_STROKE, egui::StrokeKind::Outside);
}

/// Lines between cells `step` pixels big over `image_rect`, drawn only
/// where they are far enough apart to leave the image visible.
fn paint_grid(
    painter: &egui::Painter,
    image_rect: Rect,
    zoom: f32,
    step: [u32; 2],
    color: Color32,
) {
    let stroke = Stroke::new(1.0, color);
    let clip = painter.clip_rect().intersect(image_rect);
    let spacing = |pixels: u32| pixels_f32(pixels) * zoom;
    let (across, down) = (spacing(step[0]), spacing(step[1]));
    if across >= MIN_GRID_SPACING {
        for x in grid_lines(image_rect.left(), across, clip.x_range()) {
            painter.vline(x, clip.y_range(), stroke);
        }
    }
    if down >= MIN_GRID_SPACING {
        for y in grid_lines(image_rect.top(), down, clip.y_range()) {
            painter.hline(clip.x_range(), y, stroke);
        }
    }
}

/// The lines `spacing` apart from `start` that fall inside `visible`.
fn grid_lines(start: f32, spacing: f32, visible: egui::Rangef) -> impl Iterator<Item = f32> {
    let first = ((visible.min - start) / spacing).ceil().max(1.0);
    (0..)
        .map(move |line: u16| start + (first + f32::from(line)) * spacing)
        .take_while(move |x| *x < visible.max)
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

/// The nearest corner of a cell `step` pixels big to `point` (in pixels
/// of the image), inside an image of `image` pixels.
fn snap_point(point: Pos2, step: [u32; 2], image: [u32; 2]) -> [u32; 2] {
    let snap = |at: f32, step: u32, side: u32| {
        let step = pixels_f32(step.max(1));
        let snapped = ((at / step).round() * step).clamp(0.0, pixels_f32(side));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded and clamped between 0 and the image's side, a u32"
        )]
        let snapped = snapped as u32;
        snapped
    };
    [
        snap(point.x, step[0], image[0]),
        snap(point.y, step[1], image[1]),
    ]
}

/// The region between two corners, in any order; `None` if it has no
/// pixels.
fn region_between(from: [u32; 2], to: [u32; 2]) -> Option<PixelRegion> {
    let [x, y] = [from[0].min(to[0]), from[1].min(to[1])];
    let [width, height] = [from[0].abs_diff(to[0]), from[1].abs_diff(to[1])];
    (width > 0 && height > 0).then(|| PixelRegion::new(x, y, width, height))
}

/// The pixel of an image of `image` pixels at `point`, if it is on it.
fn pixel_at(point: Pos2, image: [u32; 2]) -> Option<[u32; 2]> {
    let inside = |at: f32, side: u32| (0.0..pixels_f32(side)).contains(&at);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be between 0 and the image's side, a u32"
    )]
    let pixel = (inside(point.x, image[0]) && inside(point.y, image[1]))
        .then(|| [point.x.floor() as u32, point.y.floor() as u32]);
    pixel
}

/// Where `region` is, in pixels of the image.
fn region_rect(region: PixelRegion) -> Rect {
    Rect::from_min_size(
        pos2(pixels_f32(region.x), pixels_f32(region.y)),
        vec2(pixels_f32(region.width), pixels_f32(region.height)),
    )
}

fn image_size(image: &egui::TextureHandle) -> [u32; 2] {
    image
        .size()
        .map(|side| u32::try_from(side).unwrap_or(u32::MAX))
}

fn pixels_vec(size: [u32; 2]) -> Vec2 {
    vec2(pixels_f32(size[0]), pixels_f32(size[1]))
}

fn pixels_f32(pixels: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "image sides fit the GPU's limits, far below 2^24, exact in f32"
    )]
    let pixels = pixels as f32;
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: [u32; 2] = [64, 32];

    #[test]
    fn points_snap_to_the_nearest_pixel_edge() {
        assert_eq!(snap_point(pos2(3.4, 7.6), [1, 1], IMAGE), [3, 8]);
    }

    #[test]
    fn points_snap_to_the_nearest_cell_corner() {
        assert_eq!(snap_point(pos2(23.0, 9.0), [16, 16], IMAGE), [16, 16]);
        assert_eq!(snap_point(pos2(25.0, 7.0), [16, 16], IMAGE), [32, 0]);
    }

    #[test]
    fn snapped_points_stay_on_the_image() {
        assert_eq!(snap_point(pos2(-10.0, 500.0), [1, 1], IMAGE), [0, 32]);
    }

    #[test]
    fn regions_go_between_two_corners_in_any_order() {
        let region = PixelRegion::new(16, 8, 32, 16);

        assert_eq!(region_between([16, 8], [48, 24]), Some(region));
        assert_eq!(region_between([48, 24], [16, 8]), Some(region));
        assert_eq!(region_between([48, 8], [16, 24]), Some(region));
    }

    #[test]
    fn regions_without_pixels_are_not_made() {
        assert_eq!(region_between([16, 8], [16, 24]), None);
        assert_eq!(region_between([16, 8], [48, 8]), None);
    }

    #[test]
    fn the_cells_start_as_the_sheets() {
        assert_eq!(sheet_cell(IMAGE, SpriteSheet::new(4, 2, 0)), [16, 16]);
        assert_eq!(sheet_cell(IMAGE, SpriteSheet::SINGLE), IMAGE);
        assert_eq!(sheet_cell([2, 2], SpriteSheet::new(8, 8, 0)), [1, 1]);
    }

    #[test]
    fn the_pixel_under_a_point_is_found_only_on_the_image() {
        assert_eq!(pixel_at(pos2(10.5, 3.9), IMAGE), Some([10, 3]));
        assert_eq!(pixel_at(pos2(64.0, 3.0), IMAGE), None);
        assert_eq!(pixel_at(pos2(-0.5, 3.0), IMAGE), None);
    }

    #[test]
    fn grid_lines_fall_inside_what_is_visible() {
        let lines: Vec<f32> = grid_lines(0.0, 10.0, egui::Rangef::new(15.0, 45.0)).collect();

        assert_eq!(lines, [20.0, 30.0, 40.0]);
    }

    #[test]
    fn grid_lines_skip_the_image_edge() {
        let lines: Vec<f32> = grid_lines(0.0, 10.0, egui::Rangef::new(0.0, 25.0)).collect();

        assert_eq!(lines, [10.0, 20.0]);
    }

    #[test]
    fn region_rects_are_in_pixels_of_the_image() {
        let rect = region_rect(PixelRegion::new(16, 8, 32, 16));

        assert_eq!(rect, Rect::from_min_max(pos2(16.0, 8.0), pos2(48.0, 24.0)));
    }
}
