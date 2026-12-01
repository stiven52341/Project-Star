//! The slices of the images of an asset folder (decision 88, part B), for
//! the sprites that name one: each image's are read once from the settings
//! beside it, and read again when that file changes, so sprites follow
//! their slice when the sheet is cut again.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use star_assets::{AssetFolder, AssetPath, FileWatcher};
use star_render::PixelRegion;
use star_scene::{ImageSettings, ImageSlice};

/// The slices of the images of a folder, read when first needed.
#[derive(Debug)]
pub struct SliceLibrary {
    folder: AssetFolder,
    /// The slices of each image read so far; none if its settings could
    /// not be read.
    read: HashMap<AssetPath, Vec<ImageSlice>>,
    /// The settings files watched, by their image, if they are watched.
    watcher: Option<FileWatcher<AssetPath>>,
    watched: HashSet<AssetPath>,
}

impl SliceLibrary {
    /// The slices of the images of `folder`; `hot_reload` decides whether
    /// their settings are read again when they change.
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
        if !self.read.contains_key(image) {
            self.load(image);
        }
        self.read
            .get(image)?
            .iter()
            .find(|candidate| candidate.name == slice)
            .map(|found| found.region)
    }

    /// Lets `elapsed` time pass, and forgets the slices of every image
    /// whose settings changed, so they are read again when next needed.
    pub fn forget_changed(&mut self, elapsed: Duration) {
        if let Some(watcher) = &mut self.watcher {
            let read = &mut self.read;
            watcher.poll(elapsed, |image| {
                read.remove(image);
            });
        }
    }

    fn load(&mut self, image: &AssetPath) {
        let slices = ImageSettings::read(&self.folder, image)
            .inspect_err(|error| log::warn!("the slices of \"{image}\" are not used: {error}"))
            .map(|settings| settings.slices)
            .unwrap_or_default();
        self.read.insert(image.clone(), slices);
        self.watch(image);
    }

    /// Watches the settings of `image`, even before they exist, so making
    /// them is noticed too.
    fn watch(&mut self, image: &AssetPath) {
        let Some(watcher) = &mut self.watcher else {
            return;
        };
        let file = ImageSettings::path_of(image)
            .ok()
            .and_then(|settings| self.folder.file_of(&settings));
        if let Some(file) = file
            && self.watched.insert(image.clone())
        {
            watcher.watch(image.clone(), file);
        }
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
        let mut library = SliceLibrary::new(folder, false);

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
        let mut library = SliceLibrary::new(folder, false);

        assert_eq!(library.region_of(&items(), "coin"), None);
        let broken = AssetPath::new("broken.png").unwrap();
        assert_eq!(library.region_of(&broken, "coin"), None);
    }

    #[test]
    fn with_hot_reload_slices_cut_again_are_followed() {
        let (folder, root) = folder("reload");
        let mut library = SliceLibrary::new(folder, true);
        assert_eq!(library.region_of(&items(), "coin"), None);

        fs::write(root.join("items.png.image"), SLICES).unwrap();
        library.forget_changed(DEFAULT_CHECK_INTERVAL);

        assert_eq!(
            library.region_of(&items(), "coin"),
            Some(PixelRegion::new(0, 0, 16, 16))
        );
    }

    #[test]
    fn without_hot_reload_slices_are_read_once() {
        let (folder, root) = folder("once");
        let mut library = SliceLibrary::new(folder, false);
        assert_eq!(library.region_of(&items(), "coin"), None);

        fs::write(root.join("items.png.image"), SLICES).unwrap();
        library.forget_changed(DEFAULT_CHECK_INTERVAL);

        assert_eq!(library.region_of(&items(), "coin"), None);
    }
}
