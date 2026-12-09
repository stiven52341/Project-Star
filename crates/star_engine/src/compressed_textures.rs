//! Textures on 3D surfaces compressed for the GPU ahead of time (decision
//! 96): what a game, and the editor's view, take instead of the plain
//! image once the editor kept them.

use star_assets::{AssetFolder, AssetPath, TextureCache};
use star_core::{BlockFormat, CompressedImage};
use star_scene::TextureImport;

/// The kept texture of `image` of `folder`, in the first of `formats` (those
/// the GPU reads), if `import` asks for compression and `cache` keeps it
/// made from the image as it is now; `None` otherwise, so the plain image
/// is used. A kept file that cannot be read is logged and skipped.
#[must_use]
pub fn kept_compressed(
    cache: &TextureCache,
    folder: &AssetFolder,
    image: &AssetPath,
    import: TextureImport,
    formats: &[BlockFormat],
) -> Option<CompressedImage> {
    let request = import.compression_request()?;
    if formats.is_empty() {
        return None;
    }
    let source = folder.read(image).ok()?;
    cache
        .read(image, &source, request, formats)
        .inspect_err(|error| log::warn!("{error}"))
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use star_assets::{CompressionQuality, encode_png};
    use star_core::Image;

    use super::*;

    /// A project in the temporary folder with `wall.png`, its assets and
    /// its cache, deleted when dropped.
    struct Project(std::path::PathBuf);

    impl Project {
        fn new(test_name: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("star_engine_{test_name}_{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("assets")).unwrap();
            let image = Image::from_rgba8(4, 4, vec![128; 64]).unwrap();
            fs::write(root.join("assets/wall.png"), encode_png(&image).unwrap()).unwrap();
            Self(root)
        }

        fn assets(&self) -> AssetFolder {
            AssetFolder::new(self.0.join("assets"))
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn compressed_images_are_taken_once_kept() {
        let project = Project::new("kept_compressed");
        let folder = project.assets();
        let cache = TextureCache::beside_assets(&folder).unwrap();
        let wall = AssetPath::new("wall.png").unwrap();
        let import = TextureImport {
            compression: Some(CompressionQuality::Fast),
            ..TextureImport::default()
        };
        let etc2 = [BlockFormat::Etc2];

        assert!(kept_compressed(&cache, &folder, &wall, import, &etc2).is_none());
        let request = import.compression_request().unwrap();
        cache.make(&folder, &wall, request).unwrap();

        let kept = kept_compressed(&cache, &folder, &wall, import, &etc2).unwrap();
        assert_eq!(kept.format(), BlockFormat::Etc2);
        let plain = TextureImport::default();
        assert!(kept_compressed(&cache, &folder, &wall, plain, &etc2).is_none());
        assert!(kept_compressed(&cache, &folder, &wall, import, &[]).is_none());
    }
}
