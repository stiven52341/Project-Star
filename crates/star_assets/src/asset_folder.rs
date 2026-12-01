//! The folder a game's assets are read from.

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use star_core::{EngineError, EngineResult, Image, Model, Sound};

use crate::{AssetPath, ImageFormat, ModelFormat, SoundFormat, decode_gltf};

/// Name of the asset folder of a game, next to its executable or its project.
pub const DEFAULT_ASSET_FOLDER: &str = "assets";

/// Asset files packaged with the game instead of lying in a folder, such
/// as the assets of an Android package. The platform provides them.
pub trait PackagedFiles: Debug + Send + Sync {
    /// The bytes of the file at `path`, relative to the packaged asset
    /// folder, with `/` between its parts.
    ///
    /// # Errors
    ///
    /// Returns the error of the system if the file is not packaged or
    /// cannot be read.
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>>;
}

/// The folder with a game's images, sounds and scenes, from which assets are
/// read by [`AssetPath`]: a folder on disk, or the files packaged with the
/// game.
#[derive(Debug, Clone)]
pub struct AssetFolder {
    source: Source,
}

#[derive(Debug, Clone)]
enum Source {
    Directory(PathBuf),
    Packaged(Arc<dyn PackagedFiles>),
}

impl PartialEq for AssetFolder {
    fn eq(&self, other: &Self) -> bool {
        match (&self.source, &other.source) {
            (Source::Directory(mine), Source::Directory(theirs)) => mine == theirs,
            (Source::Packaged(mine), Source::Packaged(theirs)) => Arc::ptr_eq(mine, theirs),
            _ => false,
        }
    }
}

impl Eq for AssetFolder {}

impl AssetFolder {
    /// The asset folder at `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            source: Source::Directory(root.into()),
        }
    }

    /// The assets packaged with the game in `files`.
    #[must_use]
    pub fn packaged(files: Arc<dyn PackagedFiles>) -> Self {
        Self {
            source: Source::Packaged(files),
        }
    }

    /// The folder a game uses when it does not choose one:
    /// [`DEFAULT_ASSET_FOLDER`] next to the executable if it exists (a
    /// shipped game), otherwise in the working directory (during development).
    #[must_use]
    pub fn find_default() -> Self {
        let next_to_executable = std::env::current_exe()
            .ok()
            .and_then(|executable| Some(executable.parent()?.join(DEFAULT_ASSET_FOLDER)))
            .filter(|folder| folder.is_dir());
        Self::new(next_to_executable.unwrap_or_else(|| PathBuf::from(DEFAULT_ASSET_FOLDER)))
    }

    /// Whether the assets are packaged with the game rather than in a
    /// folder on disk.
    #[must_use]
    pub const fn is_packaged(&self) -> bool {
        matches!(self.source, Source::Packaged(_))
    }

    /// Where the folder is on disk; `None` for packaged assets.
    #[must_use]
    pub fn root(&self) -> Option<&Path> {
        match &self.source {
            Source::Directory(root) => Some(root),
            Source::Packaged(_) => None,
        }
    }

    /// Where the file of the asset at `path` is on disk; `None` for
    /// packaged assets, which have no file to watch.
    #[must_use]
    pub fn file_of(&self, path: &AssetPath) -> Option<PathBuf> {
        self.root().map(|root| root.join(path.to_relative_path()))
    }

    /// The bytes of the asset at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the file does not exist or cannot be read.
    pub fn read(&self, path: &AssetPath) -> EngineResult<Vec<u8>> {
        self.read_bytes(path)
            .map_err(|error| self.cannot_read(path, &error))
    }

    /// The text of the asset at `path`, or `None` if there is no such
    /// file: for assets that may be left out, such as an image's settings.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the file exists but cannot be read
    /// or is not UTF-8 text.
    pub fn read_text_if_present(&self, path: &AssetPath) -> EngineResult<Option<String>> {
        match self.read_bytes(path) {
            Ok(bytes) => text_of(path, bytes).map(Some),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(self.cannot_read(path, &error)),
        }
    }

    fn read_bytes(&self, path: &AssetPath) -> std::io::Result<Vec<u8>> {
        match &self.source {
            Source::Directory(root) => std::fs::read(root.join(path.to_relative_path())),
            Source::Packaged(files) => files.read(path.as_str()),
        }
    }

    fn cannot_read(&self, path: &AssetPath, error: &std::io::Error) -> EngineError {
        match &self.source {
            Source::Directory(root) => EngineError::Asset(format!(
                "cannot read \"{path}\" ({}): {error}",
                root.join(path.to_relative_path()).display()
            )),
            Source::Packaged(_) => EngineError::Asset(format!(
                "cannot read \"{path}\" from the game's package: {error}"
            )),
        }
    }

    /// The text of the asset at `path`, e.g. a scene file.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the file cannot be read or is not UTF-8 text.
    pub fn read_text(&self, path: &AssetPath) -> EngineResult<String> {
        text_of(path, self.read(path)?)
    }

    /// Reads and decodes the image at `path`, in the format of its
    /// extension; an image the engine brings ([`BuiltinImage`](crate::BuiltinImage))
    /// is made without reading anything.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the format is not supported, or the
    /// file cannot be read or is not a valid image.
    pub fn load_image(&self, path: &AssetPath) -> EngineResult<Image> {
        if let Some(builtin) = path.builtin_image() {
            return builtin.image();
        }
        let format = ImageFormat::of(path)?;
        let bytes = self.read(path)?;
        format
            .decode(&bytes)
            .map_err(|error| EngineError::Asset(format!("\"{path}\": {error}")))
    }

    /// Reads and decodes the 3D model at `path`, with the files it names
    /// beside it (a `.gltf`'s buffers and images), in the format of its
    /// extension.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the format is not supported, or the
    /// file or one it names cannot be read or is not valid.
    pub fn load_model(&self, path: &AssetPath) -> EngineResult<Model> {
        match ModelFormat::of(path)? {
            ModelFormat::Gltf => {
                let bytes = self.read(path)?;
                let folder = path.as_str().rsplit_once('/').map(|(folder, _)| folder);
                let beside = |uri: &str| {
                    let joined =
                        folder.map_or_else(|| uri.to_owned(), |folder| format!("{folder}/{uri}"));
                    self.read(&AssetPath::new(&joined)?)
                };
                decode_gltf(&bytes, &beside)
                    .map_err(|error| EngineError::Asset(format!("\"{path}\": {error}")))
            }
        }
    }

    /// Reads and decodes the whole sound at `path`, in the format of its
    /// extension.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the format is not supported, or the
    /// file cannot be read or is not a valid sound.
    pub fn load_sound(&self, path: &AssetPath) -> EngineResult<Sound> {
        let format = SoundFormat::of(path)?;
        let bytes = self.read(path)?;
        format
            .decode(&bytes)
            .map_err(|error| EngineError::Asset(format!("\"{path}\": {error}")))
    }
}

/// The bytes of the asset at `path` as text.
fn text_of(path: &AssetPath, bytes: Vec<u8>) -> EngineResult<String> {
    String::from_utf8(bytes)
        .map_err(|_| EngineError::Asset(format!("\"{path}\" is not UTF-8 text")))
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::PathBuf;

    use super::AssetFolder;

    /// An empty asset folder in the temporary directory, deleted when dropped.
    pub(crate) struct TemporaryFolder(pub(crate) AssetFolder);

    impl TemporaryFolder {
        pub(crate) fn new(test_name: &str) -> Self {
            let root: PathBuf = std::env::temp_dir()
                .join(format!("star_assets_{test_name}_{}", std::process::id()));
            // Left over from an interrupted run.
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Self(AssetFolder::new(root))
        }

        /// Writes `bytes` to the file at `path`, creating its folders.
        pub(crate) fn write(&self, path: &str, bytes: &[u8]) {
            let file = self.0.root().unwrap().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
    }

    impl Drop for TemporaryFolder {
        fn drop(&mut self) {
            let _ = self.0.root().map(std::fs::remove_dir_all);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::TemporaryFolder;
    use super::*;
    use crate::png_image::test_support::one_pixel_png;

    fn path(path: &str) -> AssetPath {
        AssetPath::new(path).unwrap()
    }

    #[test]
    fn assets_are_read_from_their_folder() {
        let folder = TemporaryFolder::new("read");
        folder.write("levels/one.txt", b"hello");

        assert_eq!(folder.0.read(&path("levels/one.txt")).unwrap(), b"hello");
    }

    #[test]
    fn the_images_the_engine_brings_need_no_file() {
        let folder = TemporaryFolder::new("builtin");

        let circle = folder.0.load_image(&path(crate::CIRCLE_IMAGE)).unwrap();

        assert!(circle.width() > 1);
        assert!(folder.0.load_image(&path("@triangle")).is_err());
    }

    #[test]
    fn text_assets_must_be_utf8() {
        let folder = TemporaryFolder::new("text");
        folder.write("level.scene", "name = \"Nivel\"".as_bytes());
        folder.write("binary.scene", &[0xFF, 0xFE]);

        assert_eq!(
            folder.0.read_text(&path("level.scene")).unwrap(),
            "name = \"Nivel\""
        );
        assert!(folder.0.read_text(&path("binary.scene")).is_err());
    }

    #[test]
    fn assets_that_may_be_left_out_are_read_if_present() {
        let folder = TemporaryFolder::new("optional");
        folder.write("hero.png.image", b"format = 1");
        folder.write("broken.png.image", &[0xFF, 0xFE]);

        let present = folder.0.read_text_if_present(&path("hero.png.image"));
        assert_eq!(present.unwrap().as_deref(), Some("format = 1"));
        let missing = folder.0.read_text_if_present(&path("other.png.image"));
        assert_eq!(missing.unwrap(), None);
        assert!(
            folder
                .0
                .read_text_if_present(&path("broken.png.image"))
                .is_err()
        );
    }

    #[test]
    fn missing_assets_name_their_path_and_file() {
        let folder = TemporaryFolder::new("missing");

        let error = folder.0.read(&path("levels/none.txt")).unwrap_err();

        assert!(error.to_string().contains("\"levels/none.txt\""), "{error}");
        assert!(
            error
                .to_string()
                .contains(&folder.0.root().unwrap().display().to_string()),
            "{error}"
        );
    }

    #[test]
    fn images_are_decoded_by_their_extension() {
        let folder = TemporaryFolder::new("image");
        folder.write("sprites/dot.png", &one_pixel_png([1, 2, 3, 4]));

        let image = folder.0.load_image(&path("sprites/dot.png")).unwrap();

        assert_eq!(image.pixels(), [1, 2, 3, 4]);
    }

    #[test]
    fn sounds_are_decoded_by_their_extension() {
        let folder = TemporaryFolder::new("sound");
        folder.write(
            "sounds/tone.wav",
            include_bytes!("../test_data/tone_mono.wav"),
        );

        let sound = folder.0.load_sound(&path("sounds/tone.wav")).unwrap();

        assert_eq!(sound.channels(), 1);
    }

    #[test]
    fn corrupt_sounds_name_their_path() {
        let folder = TemporaryFolder::new("corrupt_sound");
        folder.write("broken.ogg", b"not a sound");

        let error = folder.0.load_sound(&path("broken.ogg")).unwrap_err();

        assert!(error.to_string().contains("\"broken.ogg\""), "{error}");
    }

    #[test]
    fn corrupt_images_name_their_path() {
        let folder = TemporaryFolder::new("corrupt");
        folder.write("broken.png", b"not a png");

        let error = folder.0.load_image(&path("broken.png")).unwrap_err();

        assert!(error.to_string().contains("\"broken.png\""), "{error}");
    }

    #[test]
    fn the_default_folder_is_called_assets() {
        assert!(
            AssetFolder::find_default()
                .root()
                .unwrap()
                .ends_with(DEFAULT_ASSET_FOLDER)
        );
    }

    /// Files packaged in memory, as a platform could give them.
    #[derive(Debug)]
    struct InMemory(Vec<(&'static str, &'static [u8])>);

    impl PackagedFiles for InMemory {
        fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
            self.0
                .iter()
                .find(|(name, _)| *name == path)
                .map(|(_, bytes)| bytes.to_vec())
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
        }
    }

    #[test]
    fn packaged_assets_are_read_from_the_package() {
        let files: Arc<dyn PackagedFiles> =
            Arc::new(InMemory(vec![("levels/one.scene", b"format = 1")]));
        let folder = AssetFolder::packaged(Arc::clone(&files));

        assert_eq!(
            folder.read_text(&path("levels/one.scene")).unwrap(),
            "format = 1"
        );
        assert_eq!(folder.root(), None);
        assert!(folder.is_packaged() && !AssetFolder::new("assets").is_packaged());
        assert_eq!(folder.file_of(&path("levels/one.scene")), None);
        let error = folder.read(&path("levels/two.scene")).unwrap_err();
        assert!(error.to_string().contains("package"), "{error}");
        assert_eq!(folder, AssetFolder::packaged(files));
        assert_ne!(folder, AssetFolder::new("assets"));
    }
}
