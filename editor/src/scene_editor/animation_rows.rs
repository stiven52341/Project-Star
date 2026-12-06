//! The rows of a sprite's animations in the inspector: its `.frames` file
//! and the clip it plays from the start. Choosing them copies the file's
//! image and cells (or the clip's first slice) into the sprite, so the
//! scene shows the frame the sprite starts on. The file is only read when one is chosen, or while
//! the list of its clips is open.

use std::fs;
use std::path::Path;

use eframe::egui;
use star_engine::prelude::AssetPath;
use star_engine::star_assets::AssetFolder;
use star_engine::star_render::SpriteSheet;
use star_engine::star_scene::{ClipFrames, FrameClip, ImageSettings, SpriteFrames, SpriteOutline};

use crate::texts;

/// The `.frames`, `.anim` and `.states` files and the 3D models of the
/// assets folder, to choose from.
#[derive(Clone, Copy)]
pub(crate) struct AssetFiles<'files> {
    /// The assets folder.
    pub(crate) folder: &'files Path,
    /// The `.frames` files, for sprites, as paths inside it.
    pub(crate) paths: &'files [String],
    /// The `.anim` files, for animators, as paths inside it.
    pub(crate) keyframes: &'files [String],
    /// The `.states` files, for animators' state machines, as paths
    /// inside it.
    pub(crate) states: &'files [String],
    /// The 3D models (`.glb`, `.gltf`), for `Model` nodes.
    pub(crate) models: &'files [String],
    /// The sounds, for sound players.
    pub(crate) sounds: &'files [String],
}

impl AssetFiles<'_> {
    /// The animations of the file at `path`; `None` if it cannot be read
    /// (the reason is logged).
    fn read(&self, path: &AssetPath) -> Option<SpriteFrames> {
        fs::read_to_string(self.folder.join(path.as_str()))
            .map_err(|error| error.to_string())
            .and_then(|text| SpriteFrames::from_text(&text).map_err(|error| error.to_string()))
            .inspect_err(|error| log::warn!("\"{path}\": {error}"))
            .ok()
    }
}

/// The sprite's `.frames` file and, if it has one, its starting clip.
/// Returns whether they changed.
pub(super) fn animation_rows(
    ui: &mut egui::Ui,
    sprite: &mut SpriteOutline,
    files: AssetFiles<'_>,
) -> bool {
    let mut changed = frames_row(ui, sprite, files);
    if sprite.frames.is_some() {
        changed |= starting_clip_row(ui, sprite, files);
    }
    changed
}

fn frames_row(ui: &mut egui::Ui, sprite: &mut SpriteOutline, files: AssetFiles<'_>) -> bool {
    let texts = texts::current();
    ui.weak(texts.animations())
        .on_hover_text(texts.animations_hint());
    let current = sprite.frames.as_ref().map(|path| path.as_str().to_owned());
    let mut chosen = None;
    egui::ComboBox::from_id_salt("sprite_frames")
        .selected_text(current.as_deref().unwrap_or(texts.no_animations()))
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.is_none(), texts.no_animations())
                .clicked()
            {
                chosen = Some(None);
            }
            for path in files.paths {
                if ui
                    .selectable_label(current.as_ref() == Some(path), path)
                    .clicked()
                {
                    chosen = Some(Some(path));
                }
            }
        });
    ui.end_row();
    let Some(chosen) = chosen else {
        return false;
    };
    let chosen = chosen.and_then(|path| AssetPath::new(path).ok());
    if chosen.as_ref().map(AssetPath::as_str) == current.as_deref() {
        return false;
    }
    sprite.animation = None;
    if let Some(path) = &chosen
        && let Some(frames) = files.read(path)
    {
        let first = frames.clips.first();
        take_sheet(sprite, &frames, first);
        size_by_slice(sprite, files.folder);
        sprite.animation = first.map(|clip| clip.name.clone());
    }
    sprite.frames = chosen;
    true
}

fn starting_clip_row(ui: &mut egui::Ui, sprite: &mut SpriteOutline, files: AssetFiles<'_>) -> bool {
    let texts = texts::current();
    ui.weak(texts.starting_clip());
    let mut changed = false;
    egui::ComboBox::from_id_salt("sprite_starting_clip")
        .selected_text(
            sprite
                .animation
                .as_deref()
                .unwrap_or(texts.no_starting_clip()),
        )
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(sprite.animation.is_none(), texts.no_starting_clip())
                .clicked()
                && sprite.animation.is_some()
            {
                sprite.animation = None;
                changed = true;
            }
            let Some(frames) = sprite.frames.as_ref().and_then(|path| files.read(path)) else {
                return;
            };
            for clip in &frames.clips {
                let current = sprite.animation.as_deref() == Some(clip.name.as_str());
                if ui.selectable_label(current, &clip.name).clicked() && !current {
                    sprite.animation = Some(clip.name.clone());
                    take_sheet(sprite, &frames, Some(clip));
                    size_by_slice(sprite, files.folder);
                    changed = true;
                }
            }
        });
    ui.end_row();
    changed
}

/// Gives `sprite` the image and cells of `frames`, showing the first frame
/// of `clip` (the first cell without one), as the game will: a clip of
/// slices shows its first slice whole, a clip of cells no slice.
fn take_sheet(sprite: &mut SpriteOutline, frames: &SpriteFrames, clip: Option<&FrameClip>) {
    sprite.texture = frames.texture.clone();
    match clip.map(|clip| &clip.frames) {
        Some(ClipFrames::Slices(slices)) => {
            sprite.slice = slices.first().cloned();
            sprite.sheet = SpriteSheet::new(1, 1, 0);
        }
        cells => {
            let first = match cells {
                Some(ClipFrames::Cells(cells)) => cells.first().copied().unwrap_or(0),
                _ => 0,
            };
            sprite.slice = None;
            sprite.sheet = SpriteSheet::new(frames.columns, frames.rows, first);
        }
    }
}

/// Gives a sprite that shows a slice the size the game gives it: the
/// slice's pixels divided by its image's pixels per unit, if the image's
/// settings (in the `assets` folder) give them and have the slice.
fn size_by_slice(sprite: &mut SpriteOutline, assets: &Path) {
    let Some(name) = &sprite.slice else {
        return;
    };
    let Ok(settings) = ImageSettings::read(&AssetFolder::new(assets), &sprite.texture) else {
        return;
    };
    let size = settings
        .slice(name)
        .and_then(|slice| settings.size_of([slice.region.width, slice.region.height]));
    if let Some(size) = size {
        sprite.size = size;
    }
}

#[cfg(test)]
mod tests {
    use star_engine::prelude::Vec2;

    use super::*;
    use crate::scene_editor::components::sprite_of;

    #[test]
    fn sprites_take_the_image_and_first_frame_of_their_clip() {
        let frames = SpriteFrames::from_text(
            "format = 1\ntexture = \"hero.png\"\ncolumns = 4\nrows = 2\n\
             [[clip]]\nname = \"run\"\nframes = [5, 6]\n",
        )
        .unwrap();
        let mut sprite = sprite_of(AssetPath::new("other.png").unwrap(), Vec2::ONE);

        take_sheet(&mut sprite, &frames, frames.clips.first());

        assert_eq!(sprite.texture.as_str(), "hero.png");
        assert_eq!(sprite.sheet, SpriteSheet::new(4, 2, 5));
        take_sheet(&mut sprite, &frames, None);
        assert_eq!(sprite.sheet.frame(), 0);
    }

    #[test]
    fn clips_of_slices_show_their_first_slice_at_its_size() {
        let assets = std::env::temp_dir().join("animation_rows_slices");
        let _ = fs::remove_dir_all(&assets);
        fs::create_dir_all(&assets).unwrap();
        fs::write(
            assets.join("knight.png.image"),
            "format = 1\npixels_per_unit = 16.0\n\
             [[slice]]\nname = \"swing\"\nregion = [0, 0, 48, 32]\n",
        )
        .unwrap();
        let frames = SpriteFrames::from_text(
            "format = 1\ntexture = \"knight.png\"\ncolumns = 4\n\
             [[clip]]\nname = \"attack\"\nslices = [\"swing\"]\n\
             [[clip]]\nname = \"idle\"\nframes = [2]\n",
        )
        .unwrap();
        let mut sprite = sprite_of(AssetPath::new("other.png").unwrap(), Vec2::ONE);

        take_sheet(&mut sprite, &frames, frames.clip("attack"));
        size_by_slice(&mut sprite, &assets);

        assert_eq!(sprite.slice.as_deref(), Some("swing"));
        assert_eq!(sprite.sheet, SpriteSheet::new(1, 1, 0));
        assert_eq!(sprite.size, Vec2::new(3.0, 2.0));
        take_sheet(&mut sprite, &frames, frames.clip("idle"));
        assert_eq!(sprite.slice, None);
        assert_eq!(sprite.sheet, SpriteSheet::new(4, 1, 2));
    }
}
