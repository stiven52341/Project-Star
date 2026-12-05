//! `.frames` files of the game's asset folder, read for the sprites that
//! play their clips.

use std::collections::HashMap;

use star_engine::star_assets::{AssetFolder, AssetPath};
use star_engine::star_scene::{ClipFrames, FrameClip, ImageSettings, SpriteFrames};
use star_script_runtime::animations::{SheetClip, SheetClips, SheetFrames};

/// Reads the `.frames` file at `path` of the asset `folder`, with the
/// slices and pixels per unit of its image's settings if a clip shows
/// slices (a sheet of cells only does not read them).
///
/// # Errors
///
/// Why the file, or the settings its clips of slices need, could not be
/// read, for the warning the game writes.
pub fn read_frames(folder: &AssetFolder, path: &str) -> Result<SheetClips, String> {
    let frames = AssetPath::new(path)
        .and_then(|path| folder.read_text(&path))
        .and_then(|text| SpriteFrames::from_text(&text))
        .map_err(|error| error.to_string())?;
    let shows_slices = frames
        .clips
        .iter()
        .any(|clip| matches!(clip.frames, ClipFrames::Slices(_)));
    let settings = if shows_slices {
        ImageSettings::read(folder, &frames.texture).map_err(|error| error.to_string())?
    } else {
        ImageSettings::default()
    };
    Ok(SheetClips {
        texture: frames.texture.as_str().to_owned(),
        columns: i32::from(frames.columns),
        rows: i32::from(frames.rows),
        pixels_per_unit: settings.pixels_per_unit,
        slice_sizes: slice_sizes(&settings),
        clips: frames.clips.iter().map(sheet_clip).collect(),
    })
}

/// The width and height in pixels of each slice of `settings`, by name.
fn slice_sizes(settings: &ImageSettings) -> HashMap<String, [f32; 2]> {
    settings
        .slices
        .iter()
        .map(|slice| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "image sides fit the GPU's limits, far below 2^24, exact in f32"
            )]
            let size = [slice.region.width as f32, slice.region.height as f32];
            (slice.name.clone(), size)
        })
        .collect()
}

/// A clip with the words and values of StarScript's `Sprite`.
fn sheet_clip(clip: &FrameClip) -> SheetClip {
    let frames = match &clip.frames {
        // A valid sheet has at most `u16::MAX` squared cells, past `i32`
        // only in sheets no image could hold.
        ClipFrames::Cells(cells) => SheetFrames::Cells(
            cells
                .iter()
                .map(|&frame| i32::try_from(frame).unwrap_or(i32::MAX))
                .collect(),
        ),
        ClipFrames::Slices(slices) => SheetFrames::Slices(slices.clone()),
    };
    SheetClip {
        name: clip.name.clone(),
        frames,
        speed: clip.speed,
        looping: clip.looping,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn folder(name: &str, text: &str) -> AssetFolder {
        let root = std::env::temp_dir().join(format!("star_script_engine_frames_{name}"));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("folder created");
        fs::write(root.join("hero.frames"), text).expect("frames written");
        AssetFolder::new(root)
    }

    #[test]
    fn frames_are_read_with_their_clips() {
        let text = "format = 1\ntexture = \"hero.png\"\ncolumns = 4\nrows = 2\n\
                    [[clip]]\nname = \"run\"\nframes = [4, 5]\nspeed = 8.0\nlooping = false\n";

        let sheet = read_frames(&folder("read", text), "hero.frames").expect("read");

        assert_eq!(sheet.texture, "hero.png");
        assert_eq!((sheet.columns, sheet.rows), (4, 2));
        assert_eq!(
            sheet.clips,
            [SheetClip {
                name: "run".to_owned(),
                frames: SheetFrames::Cells(vec![4, 5]),
                speed: 8.0,
                looping: false,
            }]
        );
    }

    #[test]
    fn clips_of_slices_come_with_the_slices_of_their_image() {
        let text = "format = 1\ntexture = \"hero.png\"\n\
                    [[clip]]\nname = \"idle\"\nframes = [0]\n\
                    [[clip]]\nname = \"attack\"\nslices = [\"swing\"]\n";
        let folder = folder("slices", text);
        let settings = "format = 1\npixels_per_unit = 16.0\n\
                        [[slice]]\nname = \"swing\"\nregion = [0, 0, 48, 32]\n";
        fs::write(
            folder.root().expect("on disk").join("hero.png.image"),
            settings,
        )
        .expect("settings written");

        let sheet = read_frames(&folder, "hero.frames").expect("read");

        assert_eq!(sheet.pixels_per_unit, Some(16.0));
        assert_eq!(sheet.slice_sizes.get("swing"), Some(&[48.0, 32.0]));
        assert_eq!(
            sheet.clips[1].frames,
            SheetFrames::Slices(vec!["swing".to_owned()])
        );
        assert_eq!(sheet.clips[0].frames, SheetFrames::Cells(vec![0]));
    }

    #[test]
    fn sheets_of_cells_do_not_read_the_settings_of_their_image() {
        let text = "format = 1\ntexture = \"hero.png\"\n[[clip]]\nname = \"idle\"\nframes = [0]\n";
        let folder = folder("cells_only", text);
        fs::write(
            folder.root().expect("on disk").join("hero.png.image"),
            "broken",
        )
        .expect("settings written");

        let sheet = read_frames(&folder, "hero.frames").expect("read");

        assert_eq!((sheet.pixels_per_unit, sheet.slice_sizes.len()), (None, 0));
    }

    #[test]
    fn broken_or_missing_frames_are_explained() {
        let folder = folder("broken", "format = 1\ntexture = \"hero.png\"\nrows = 0\n");

        let broken = read_frames(&folder, "hero.frames").unwrap_err();
        let missing = read_frames(&folder, "nobody.frames").unwrap_err();

        assert!(broken.contains("one row"), "{broken}");
        assert!(missing.contains("nobody.frames"), "{missing}");
    }
}
