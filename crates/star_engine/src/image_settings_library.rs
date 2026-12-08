//! The settings of the images of an asset folder (decision 88, part B):
//! the slices that sprites name and how textures on 3D surfaces are made.
//! Each image's are read once from the file beside it, and read again
//! when that file changes, so sprites follow their slice when the sheet
//! is cut again, and surfaces their new settings.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use star_assets::{AssetFolder, AssetPath, FileWatcher};
use star_render::PixelRegion;
use star_scene::{ImageSettings, TextureImport};

/// The settings of the images of a folder, read when first needed.
#[derive(Debug)]
pub struct ImageSettingsLibrary {
    folder: AssetFolder,
    /// The settings of each image read so far; the defaults if its file
    /// could not be read.
    read: HashMap<AssetPath, ImageSettings>,
    /// The settings files watched, by their image, if they are watched.
    watcher: Option<FileWatcher<AssetPath>>,
    watched: HashSet<AssetPath>,
}

impl ImageSettingsLibrary {
    /// The settings of the images of `folder`; `hot_reload` decides
    /// whether they are read again when they change.
    #[must_use]
    pub fn new(folder: AssetFolder, hot_reload: bool) -> Self {
        Self {
            folder,
            read: HashMap::new(),
            watcher: hot_reload.then(FileWatcher::default),
            watched: HashSet::new(),
        }
    }

    /// The rectangle of the slice called `slice` of the image at `image`,
    /// if it has one. Settings that cannot be read are logged once each
    /// time they change, and give no slices.
    pub fn region_of(&mut self, image: &AssetPath, slice: &str) -> Option<PixelRegion> {
        self.settings(image)
            .slices
            .iter()
            .find(|candidate| candidate.name == slice)
            .map(|found| found.region)
    }

    /// How the textures of `image` on 3D surfaces are made. Settings that
    /// cannot be read are logged once each time they change, and give the
    /// defaults.
    pub fn texture_import(&mut self, image: &AssetPath) -> TextureImport {
        self.settings(image).texture
    }

    /// The settings of `image`, read the first time.
    fn settings(&mut self, image: &AssetPath) -> &ImageSettings {
        let Self {
            folder,
            read,
            watcher,
            watched: already_watched,
        } = self;
        read.entry(image.clone()).or_insert_with(|| {
            watch(folder, watcher.as_mut(), already_watched, image);
            ImageSettings::read(folder, image)
                .inspect_err(|error| {
                    log::warn!("the settings of \"{image}\" are not used: {error}");
                })
                .unwrap_or_default()
        })
    }

    /// Lets `elapsed` time pass, and forgets the settings of every image
    /// whose settings changed, so they are read again when next needed.
    pub fn forget_changed(&mut self, elapsed: Duration) {
        if let Some(watcher) = &mut self.watcher {
            let read = &mut self.read;
            watcher.poll(elapsed, |image| {
                read.remove(image);
            });
        }
    }
}

/// Watches the settings of `image` with `watcher`, if there is one, even
/// before they exist, so making them is noticed too.
fn watch(
    folder: &AssetFolder,
    watcher: Option<&mut FileWatcher<AssetPath>>,
    already_watched: &mut HashSet<AssetPath>,
    image: &AssetPath,
) {
    let Some(watcher) = watcher else {
        return;
    };
    let file = ImageSettings::path_of(image)
        .ok()
        .and_then(|settings| folder.file_of(&settings));
    if let Some(file) = file
        && already_watched.insert(image.clone())
    {
        watcher.watch(image.clone(), file);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use star_assets::DEFAULT_CHECK_INTERVAL;

    use super::*;

    const SLICES: &str = "format = 1\n[[slice]]\nname = \"coin\"\nregion = [0, 0, 16, 16]\n";

    fn folder(name: &str) -> (AssetFolder, PathBuf) {
        let root = std::env::temp_dir().join(format!("star_engine_slices_{name}"));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        (AssetFolder::new(&root), root)
    }

    fn items() -> AssetPath {
        AssetPath::new("items.png").unwrap()
    }

    #[test]
    fn slices_are_found_by_name() {
        let (folder, root) = folder("found");
        fs::write(root.join("items.png.image"), SLICES).unwrap();
        let mut library = ImageSettingsLibrary::new(folder, false);

        assert_eq!(
            library.region_of(&items(), "coin"),
            Some(PixelRegion::new(0, 0, 16, 16))
        );
        assert_eq!(library.region_of(&items(), "gem"), None);
    }

    #[test]
    fn images_without_settings_have_no_slices() {
        let (folder, root) = folder("none");
        fs::write(root.join("broken.png.image"), "format = 9").unwrap();
        let mut library = ImageSettingsLibrary::new(folder, false);

        assert_eq!(library.region_of(&items(), "coin"), None);
        let broken = AssetPath::new("broken.png").unwrap();
        assert_eq!(library.region_of(&broken, "coin"), None);
    }

    #[test]
    fn with_hot_reload_slices_cut_again_are_followed() {
        let (folder, root) = folder("reload");
        let mut library = ImageSettingsLibrary::new(folder, true);
        assert_eq!(library.region_of(&items(), "coin"), None);

        fs::write(root.join("items.png.image"), SLICES).unwrap();
        library.forget_changed(DEFAULT_CHECK_INTERVAL);

        assert_eq!(
            library.region_of(&items(), "coin"),
            Some(PixelRegion::new(0, 0, 16, 16))
        );
    }

    #[test]
    fn textures_on_surfaces_are_made_as_the_settings_say() {
        let (folder, root) = folder("surfaces");
        fs::write(
            root.join("items.png.image"),
            "format = 1\nwrap = \"mirror\"\n",
        )
        .unwrap();
        fs::write(root.join("other.png.image"), "format = 1\nanisotropy = 3\n").unwrap();
        let mut library = ImageSettingsLibrary::new(folder, false);

        let mirrored = library.texture_import(&items());
        let invalid = library.texture_import(&AssetPath::new("other.png").unwrap());

        assert_eq!(mirrored.wrap, star_render::TextureWrap::Mirror);
        assert_eq!(
            invalid,
            TextureImport::default(),
            "invalid settings give the defaults"
        );
    }

    #[test]
    fn without_hot_reload_slices_are_read_once() {
        let (folder, root) = folder("once");
        let mut library = ImageSettingsLibrary::new(folder, false);
        assert_eq!(library.region_of(&items(), "coin"), None);

        fs::write(root.join("items.png.image"), SLICES).unwrap();
        library.forget_changed(DEFAULT_CHECK_INTERVAL);

        assert_eq!(library.region_of(&items(), "coin"), None);
    }
}
