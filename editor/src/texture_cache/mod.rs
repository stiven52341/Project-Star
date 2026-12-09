//! The project's textures compressed for the GPU (decision 96, T4c2): a
//! thread of their own looks over the images every moment, compresses
//! those whose settings ask for it when they or their settings change,
//! and deletes the kept textures of the rest, so the window never waits
//! for the slow encoder. Images painted in the editor or changed outside
//! it are followed the same way.

mod sweep;

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use star_engine::prelude::AssetPath;
use star_engine::star_assets::TextureCache;

use self::sweep::Sweeper;

/// Name of the thread, as debuggers and crash reports show it.
const THREAD_NAME: &str = "texture compression";
/// How long the thread rests between looks over the images: soon enough
/// to follow a change of settings, and only a few file dates each time.
const SWEEP_INTERVAL: Duration = Duration::from_secs(1);

/// How the compressed textures of an image that asks for them are going.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CompressionStatus {
    /// Being made now.
    Compressing,
    /// Made, and current.
    Done,
    /// Its texture is `width` by `height` pixels (once shrunk to its
    /// largest side), and only sides that are multiples of 4 can be.
    UnevenSides { width: u32, height: u32 },
    /// They could not be made, for this reason.
    Failed(String),
}

/// The thread that keeps a project's compressed textures, and how each
/// image's are going.
pub(crate) struct TextureCompression {
    /// Dropped to end the thread.
    _stop: Sender<()>,
    reports: Receiver<(AssetPath, Option<CompressionStatus>)>,
    statuses: HashMap<String, CompressionStatus>,
}

impl TextureCompression {
    /// Starts keeping the compressed textures of the project in
    /// `project`, whose images are in `assets`; `on_report` runs on the
    /// thread after each change of status (e.g. to redraw the editor).
    ///
    /// # Errors
    ///
    /// Returns the error of the operating system if it refused the thread.
    pub(crate) fn start(
        project: &Path,
        assets: &Path,
        on_report: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (stop, stopped) = mpsc::channel::<()>();
        let (reporter, reports) = mpsc::channel();
        let mut sweeper = Sweeper::new(assets, TextureCache::of_project(project));
        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                let mut report = |image: &AssetPath, status| {
                    let heard = reporter.send((image.clone(), status)).is_ok();
                    on_report();
                    heard
                };
                while sweeper.sweep(&mut report)
                    && stopped.recv_timeout(SWEEP_INTERVAL) == Err(RecvTimeoutError::Timeout)
                {
                }
            })?;
        Ok(Self {
            _stop: stop,
            reports,
            statuses: HashMap::new(),
        })
    }

    /// Takes the changes of status the thread reported since the last call.
    pub(crate) fn update(&mut self) {
        for (image, status) in self.reports.try_iter() {
            match status {
                Some(status) => self.statuses.insert(image.to_string(), status),
                None => self.statuses.remove(image.as_str()),
            };
        }
    }

    /// How the compressed textures of the image at `path` of the assets
    /// folder are going; `None` until the thread looks at it, or while it
    /// does not ask for them.
    pub(crate) fn status(&self, path: &str) -> Option<&CompressionStatus> {
        self.statuses.get(path)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Instant;

    use star_engine::star_assets::encode_png;
    use star_engine::star_core::Image;

    use super::*;
    use crate::project::TestDirectory;

    /// Long enough to compress a tiny image on a slow machine.
    const TIMEOUT: Duration = Duration::from_secs(30);

    #[test]
    fn the_thread_reports_each_image_compressed() {
        let directory = TestDirectory::new("texture_compression");
        let assets = directory.path().join("assets");
        fs::create_dir_all(&assets).unwrap();
        let image = Image::from_rgba8(4, 4, vec![255; 64]).unwrap();
        fs::write(assets.join("tile.png"), encode_png(&image).unwrap()).unwrap();
        fs::write(
            assets.join("tile.png.image"),
            "format = 1\ncompression = \"fast\"",
        )
        .unwrap();

        let mut compression = TextureCompression::start(directory.path(), &assets, || {}).unwrap();

        let started = Instant::now();
        while compression.status("tile.png") != Some(&CompressionStatus::Done) {
            assert!(started.elapsed() < TIMEOUT, "never compressed");
            thread::sleep(Duration::from_millis(10));
            compression.update();
        }
    }
}
