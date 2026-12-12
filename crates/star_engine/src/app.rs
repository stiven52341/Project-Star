//! Application builder: the starting point of every game.

use std::path::PathBuf;

use star_assets::AssetFolder;
use star_audio::{Audio, AudioOutput};
use star_core::{EngineError, EngineResult};
use star_ecs::{Schedule, Stage, World};
use star_input::{ActionMap, Input};
use star_math::Vec2;
use star_physics::DEFAULT_GRAVITY;
use star_platform::{TargetPlatform, WindowConfig, WindowSize, run_event_loop};
use star_render::{Color, FitMode, GraphicsBackend, RendererConfig, ShadowSettings};

use crate::fallback_logger;
use crate::game::{EmptyGame, Game};
use crate::game_assets::GameAssets;
use crate::runtime::{Runtime, engine_world};

/// The environment variable the editor gives the games it plays (“Play”
/// and “Play compiled”), so they know they are not exported.
pub const PLAYED_FROM_EDITOR_VARIABLE: &str = "PROJECTSTAR_PLAYED_FROM_EDITOR";

/// Whether the editor started this game: what shows its frames per second
/// by default (decision 85).
#[must_use]
pub fn played_from_editor() -> bool {
    std::env::var_os(PLAYED_FROM_EDITOR_VARIABLE).is_some()
}

/// A game application, configured with a builder and started with
/// [`App::run_game`] (or [`App::run`] for an empty window).
#[derive(Debug)]
pub struct App {
    window_config: WindowConfig,
    renderer_config: RendererConfig,
    clear_color: Color,
    actions: ActionMap,
    schedule: Schedule,
    assets: AssetFolder,
    hot_reload: bool,
    gravity: Vec2,
    platform: TargetPlatform,
    fps_shown: bool,
    sound_groups: Vec<(String, f32)>,
}

impl App {
    /// Creates an application with default settings for the current platform.
    #[must_use]
    pub fn new() -> Self {
        Self {
            window_config: WindowConfig::default(),
            renderer_config: RendererConfig::default(),
            clear_color: Color::BLACK,
            actions: ActionMap::new(),
            schedule: Schedule::new(),
            assets: default_asset_folder(),
            hot_reload: cfg!(debug_assertions),
            gravity: DEFAULT_GRAVITY,
            platform: TargetPlatform::current(),
            fps_shown: false,
            sound_groups: Vec::new(),
        }
    }

    /// Shows the frames-per-second counter from the start, or not (the
    /// default). F3 shows and hides it while playing, and the game can
    /// through the world's [`FpsDisplay`](crate::FpsDisplay).
    #[must_use]
    pub const fn with_fps_shown(mut self, shown: bool) -> Self {
        self.fps_shown = shown;
        self
    }

    /// Casts the game's shadows as `settings` say (decision 100): which
    /// lights that follow the project cast one and how sharp, the sharpest
    /// any light casts, and how far the sun's reaches. By default only
    /// lights that ask for a shadow cast one.
    #[must_use]
    pub const fn with_shadows(mut self, settings: ShadowSettings) -> Self {
        self.renderer_config.shadows = settings;
        self
    }

    /// Starts each group of sounds of `groups` (a name and a volume) at its
    /// volume (decision 87).
    #[must_use]
    pub fn with_sound_groups(mut self, groups: Vec<(String, f32)>) -> Self {
        self.sound_groups = groups;
        self
    }

    /// Sets the window title.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.window_config.title = title.into();
        self
    }

    /// Sets the initial window size, in logical pixels.
    #[must_use]
    pub fn with_window_size(mut self, width: u32, height: u32) -> Self {
        self.window_config.size = WindowSize::new(width, height);
        self
    }

    /// Makes the game for screens `width_part` to `height_part` (16 to 9,
    /// 4 to 3…): its window opens with that shape, as tall as the default
    /// window, and windows of other shapes show it as
    /// [`with_fit_mode`](Self::with_fit_mode) says.
    #[must_use]
    pub const fn with_aspect(mut self, width_part: u32, height_part: u32) -> Self {
        self.window_config.size = WindowSize::of_aspect(width_part, height_part);
        self.renderer_config.screen_fit.designed = (width_part, height_part);
        self
    }

    /// Chooses what windows of another shape than the game's keep of its
    /// view: its height (the default), its width, or all of it.
    #[must_use]
    pub const fn with_fit_mode(mut self, mode: FitMode) -> Self {
        self.renderer_config.screen_fit.mode = mode;
        self
    }

    /// Chooses the native graphics API (DirectX 12, Vulkan, Metal, OpenGL).
    #[must_use]
    pub fn with_graphics_backend(mut self, backend: GraphicsBackend) -> Self {
        self.renderer_config.backend = backend;
        self
    }

    /// Enables or disables vertical synchronization.
    #[must_use]
    pub fn with_vsync(mut self, enabled: bool) -> Self {
        self.renderer_config.vsync = enabled;
        self
    }

    /// Sets the color the screen is filled with before drawing each frame.
    #[must_use]
    pub fn with_clear_color(mut self, color: Color) -> Self {
        self.clear_color = color;
        self
    }

    /// Sets the actions the game asks for, e.g. `"jump"`, and their bindings.
    #[must_use]
    pub fn with_actions(mut self, actions: ActionMap) -> Self {
        self.actions = actions;
        self
    }

    /// Runs `system` every frame in `stage`, after the systems added before.
    /// Systems see the world the game sees, with the engine's resources
    /// (see [`EngineWorld`](crate::EngineWorld)).
    #[must_use]
    pub fn with_system(
        mut self,
        stage: Stage,
        system: impl FnMut(&mut World) -> EngineResult<()> + 'static,
    ) -> Self {
        self.schedule.add_system(stage, system);
        self
    }

    /// Reads the game's assets from the folder at `root`, instead of the
    /// default one: the assets packaged with the game where the system
    /// packages them (Android), [`AssetFolder::find_default`] elsewhere.
    #[must_use]
    pub fn with_asset_folder(mut self, root: impl Into<PathBuf>) -> Self {
        self.assets = AssetFolder::new(root);
        self
    }

    /// Reads the game's assets from the folder at `root` while it is
    /// developed, but keeps the assets packaged with the game where the
    /// system packages them (Android), since that folder is not there.
    /// Examples use it to find their assets wherever they are run from.
    #[must_use]
    pub fn with_development_assets(mut self, root: impl Into<PathBuf>) -> Self {
        if !self.assets.is_packaged() {
            self.assets = AssetFolder::new(root);
        }
        self
    }

    /// Enables or disables hot-reload: while the game runs, the textures
    /// loaded from files are updated when their files change. Enabled by
    /// default in debug builds, to see changes without restarting the game,
    /// and disabled in release builds, where assets do not change.
    #[must_use]
    pub fn with_hot_reload(mut self, enabled: bool) -> Self {
        self.hot_reload = enabled;
        self
    }

    /// Sets the pull on the bodies of the 2D physics, in world units per
    /// second squared: Earth's downwards by default ([`DEFAULT_GRAVITY`]),
    /// zero for games seen from above.
    #[must_use]
    pub const fn with_gravity(mut self, gravity: Vec2) -> Self {
        self.gravity = gravity;
        self
    }

    /// The pull on the bodies of the 2D physics.
    #[must_use]
    pub const fn gravity(&self) -> Vec2 {
        self.gravity
    }

    /// Whether asset files are reloaded when they change.
    #[must_use]
    pub fn hot_reload(&self) -> bool {
        self.hot_reload
    }

    /// The folder the game's assets are read from.
    #[must_use]
    pub fn asset_folder(&self) -> &AssetFolder {
        &self.assets
    }

    /// Window title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.window_config.title
    }

    /// Native graphics API requested for rendering.
    #[must_use]
    pub fn graphics_backend(&self) -> GraphicsBackend {
        self.renderer_config.backend
    }

    /// Platform the application is running on.
    #[must_use]
    pub fn platform(&self) -> TargetPlatform {
        self.platform
    }

    /// Opens a window that only shows the clear color, until it is closed.
    ///
    /// # Errors
    ///
    /// Same as [`App::run_game`].
    pub fn run(self) -> EngineResult<()> {
        self.run_game(EmptyGame)
    }

    /// Opens the window and runs `game` until the window is closed. If the
    /// game installed no logger, the engine's warnings and errors are
    /// written to the standard error output.
    ///
    /// # Errors
    ///
    /// Returns an error if the platform is not supported, the window or the
    /// renderer cannot be created, the game fails to start, a system fails,
    /// or the GPU fails while rendering.
    pub fn run_game(self, game: impl Game) -> EngineResult<()> {
        if !self.platform.is_supported() {
            return Err(EngineError::UnsupportedPlatform(self.platform.to_string()));
        }
        fallback_logger::install();
        let input = Input::with_actions(self.actions);
        // Kept open on this thread until the window closes.
        let audio_output = open_audio();
        let audio = audio_output
            .as_ref()
            .map_or_else(Audio::silent, AudioOutput::audio);
        for (group, volume) in &self.sound_groups {
            if let Err(error) = audio.set_group_volume(group, *volume) {
                log::warn!("The sound group \"{group}\" starts at full volume: {error}");
            }
        }
        let mut world = engine_world(input, audio, self.gravity);
        world.insert_resource(crate::FpsDisplay {
            shown: self.fps_shown,
        });
        let mut runtime = Runtime::new(
            game,
            self.renderer_config,
            self.clear_color,
            world,
            self.schedule,
            GameAssets::new(self.assets, self.hot_reload),
        );
        run_event_loop(self.window_config, &mut runtime)
    }
}

/// The system's audio device, or `None` (and a warning) if there is none:
/// the game still runs, without sound.
fn open_audio() -> Option<AudioOutput> {
    AudioOutput::open_default()
        .inspect_err(|error| log::warn!("The game will be silent: {error}"))
        .ok()
}

/// The assets packaged with the game if the system packages them, or else
/// the default folder on disk.
fn default_asset_folder() -> AssetFolder {
    star_platform::PackagedAssets::of_this_game().map_or_else(AssetFolder::find_default, |files| {
        AssetFolder::packaged(std::sync::Arc::new(PlatformPackage(files)))
    })
}

/// The platform's packaged assets, as files of an [`AssetFolder`].
#[derive(Debug)]
struct PlatformPackage(star_platform::PackagedAssets);

impl star_assets::PackagedFiles for PlatformPackage {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        self.0.read(path)
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use star_render::ScreenFit;

    use super::*;

    #[test]
    fn builder_sets_title() {
        let app = App::new().with_title("My Game");

        assert_eq!(app.title(), "My Game");
    }

    #[test]
    fn builder_shapes_the_window() {
        let app = App::new().with_aspect(4, 3).with_fit_mode(FitMode::Expand);

        assert_eq!(app.window_config.size, WindowSize::new(960, 720));
        assert_eq!(
            app.renderer_config.screen_fit,
            ScreenFit::new(FitMode::Expand, (4, 3))
        );
    }

    #[test]
    fn builder_sets_graphics_backend() {
        let app = App::new().with_graphics_backend(GraphicsBackend::Vulkan);

        assert_eq!(app.graphics_backend(), GraphicsBackend::Vulkan);
    }

    #[test]
    fn builder_adds_systems_to_their_stage() {
        let app = App::new()
            .with_system(Stage::Update, |_| Ok(()))
            .with_system(Stage::Last, |_| Ok(()));

        assert_eq!(app.schedule.system_count(Stage::Update), 1);
        assert_eq!(app.schedule.system_count(Stage::First), 0);
    }

    #[test]
    fn builder_sets_the_asset_folder() {
        let app = App::new().with_asset_folder("my_game/assets");

        assert_eq!(
            app.asset_folder().root(),
            Some(std::path::Path::new("my_game/assets"))
        );
    }

    #[test]
    fn development_assets_are_read_from_their_folder_off_android() {
        let app = App::new().with_development_assets("my_game/assets");

        assert_eq!(
            app.asset_folder().root(),
            Some(std::path::Path::new("my_game/assets"))
        );
    }

    #[test]
    fn builder_sets_hot_reload() {
        assert!(!App::new().with_hot_reload(false).hot_reload());
        assert!(App::new().with_hot_reload(true).hot_reload());
    }

    #[test]
    fn new_app_picks_backend_automatically() {
        assert_eq!(App::new().graphics_backend(), GraphicsBackend::Auto);
    }
}
