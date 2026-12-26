//! A StarScript game run by the engine's game loop.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use star_engine::EngineWorld as _;
use star_engine::FpsDisplay;
use star_engine::app::App;
use star_engine::game::{Game, GameContext};
use star_engine::script_nodes::ScriptNodes;
use star_engine::sound_players::listener_of;
use star_engine::star_audio::{Audio, Reach, VoiceId, hear};
use star_engine::star_core::EngineResult;
use star_engine::star_ecs::World;
use star_engine::star_input::Input;
use star_engine::star_math::Vec2;
use star_engine::star_render::{AmbientLight, Camera, Frame};
use star_script_runtime::nodes::Host;

use crate::input::{apply_mouse_capture, share_actions, share_mouse_motion, share_pointer};
use crate::mirror::{
    engine_color, mirror_nodes, script_camera, sync_bodies, with_script_camera_3d,
};

/// Runs the game that `new_game` creates in `app`, whose input actions are
/// `actions` (in the order they were declared to the runtime). The game is
/// created once the runtime can load scenes and sounds, so its `init` can
/// load them too.
///
/// # Errors
///
/// The error creating the game, or the engine's running it.
pub fn run<H: Host>(
    app: App,
    actions: &[&str],
    new_game: impl FnOnce() -> EngineResult<H::Game>,
) -> EngineResult<()> {
    run_with_step::<H>(app, actions, new_game, |_| {})
}

/// [`run`], calling `between_frames` before each frame's code runs, with
/// the seconds since the last frame: where the interpreted player reloads
/// the scripts saved while the game plays (decision 76). Compiled games
/// use [`run`].
///
/// # Errors
///
/// The error creating the game, or the engine's running it.
pub fn run_with_step<H: Host>(
    app: App,
    actions: &[&str],
    new_game: impl FnOnce() -> EngineResult<H::Game>,
    between_frames: impl FnMut(f32) + 'static,
) -> EngineResult<()> {
    let audio = crate::connect_runtime(app.asset_folder());
    let game = new_game()?;
    app.run_game(EngineGame::<H, _> {
        between_frames,
        audio,
        game,
        actions: actions.iter().map(|name| (*name).to_owned()).collect(),
        nodes: Vec::new(),
        pending: Vec::new(),
        known: HashMap::new(),
        mirror: ScriptNodes::new(),
    })
}

/// Connects a StarScript game with the engine's game loop.
struct EngineGame<H: Host, S> {
    /// What runs between two frames, before the frame's code.
    between_frames: S,
    /// Where `Sound`s play: silent until the engine gives the game its audio.
    audio: Rc<RefCell<Audio>>,
    game: H::Game,
    actions: Vec<String>,
    /// Reused list of the nodes whose code runs in a frame.
    nodes: Vec<H::Node>,
    /// Reused list of the nodes still to mirror, with their parent's number.
    pending: Vec<(H::Node, Option<u64>)>,
    /// Reused map of the nodes of the tree by their number, to tell bodies
    /// what they touch.
    known: HashMap<u64, H::Node>,
    /// The node of the engine's world that mirrors each node of the game.
    mirror: ScriptNodes,
}

impl<H: Host, S: FnMut(f32) + 'static> Game for EngineGame<H, S> {
    fn start(&mut self, context: &mut GameContext<'_>) -> EngineResult<()> {
        *self.audio.borrow_mut() = context.world().audio();
        H::start_game(&self.game);
        Ok(())
    }

    fn update(&mut self, world: &mut World) {
        if let Some(input) = world.input() {
            share_actions(&input, &self.actions);
            share_mouse_motion(&input);
            share_pointer(
                &input,
                &self.shaken_view(world),
                world.window_size(),
                world.screen_fit(),
            );
        }
        let delta = world.time().delta_seconds();
        (self.between_frames)(delta);
        let root = H::game(&self.game).root().clone();
        sync_bodies::<H>(
            world,
            &mut self.mirror,
            &root,
            &mut self.known,
            &mut self.nodes,
        );
        star_script_runtime::tasks::frame_started(delta);
        star_script_runtime::game::run_frame::<H>(&self.game, delta, &mut self.nodes);
        star_script_runtime::tasks::resume();
        star_script_runtime::cameras::follow::<H>(
            &root,
            delta,
            shown_per_view_height(world),
            &mut self.nodes,
        );
        if let Some(mut input) = world.resource_mut::<Input>() {
            apply_mouse_capture(&mut input);
        }
        if let Some(shown) = star_script_runtime::fps::take_request()
            && let Some(mut display) = world.resource_mut::<FpsDisplay>()
        {
            display.shown = shown;
        }
        mirror_nodes::<H>(world, &mut self.mirror, &root, &mut self.pending);
        self.place_sounds(world, &root);
    }

    fn draw(&self, world: &World, frame: &mut Frame) {
        let fields = H::game(&self.game);
        frame.set_clear_color(fields.background.read(engine_color::<H>));
        let ambient = fields.ambient.read(engine_color::<H>);
        frame.set_ambient_light(AmbientLight::new(ambient, 1.0));
        let ambient_2d = fields.ambient_2d.read(engine_color::<H>);
        frame.set_ambient_light_2d(AmbientLight::new(ambient_2d, 1.0));
        frame.set_camera(self.shaken_view(world));
    }

    fn is_finished(&self) -> bool {
        H::game(&self.game).is_quit_requested()
    }
}

impl<H: Host, S> EngineGame<H, S> {
    /// Makes the sounds of the spatial players under `root` heard from the
    /// game's camera: quieter with their distance, and from their side.
    fn place_sounds(&self, world: &World, root: &H::Node) {
        let listener = listener_of(&self.view(world));
        let audio = self.audio.borrow();
        star_script_runtime::sound_players::spatial_voices::<H>(root, &mut |spatial| {
            let [near, far] = spatial.reach;
            let (volume, pan) = hear(&listener, spatial.position, Reach { near, far });
            let voice = VoiceId::from_bits(spatial.voice.0);
            audio.set_voice_volume(voice, spatial.volume * volume);
            audio.set_voice_pan(voice, pan);
        });
    }

    /// What the player sees: [`Self::view`], moved by the shake of the
    /// camera it is seen from. Past the limits of a 2D camera too, or a
    /// level as large as the screen could not shake.
    fn shaken_view(&self, world: &World) -> Camera {
        let fields = H::game(&self.game);
        let [x, y] = if let Some(camera) = fields.camera_3d.get() {
            H::camera_3d(&camera).shake.offset()
        } else {
            fields.camera.read(|camera| {
                camera
                    .as_ref()
                    .map_or([0.0, 0.0], |camera| H::camera_2d(camera).shake.offset())
            })
        };
        self.view(world).moved_across(Vec2::new(x, y))
    }

    /// The engine's camera that shows the game from its `camera_3d`, or
    /// else from its `camera`, without its shake.
    fn view(&self, world: &World) -> Camera {
        let fields = H::game(&self.game);
        if let Some(camera) = fields.camera_3d.get() {
            return with_script_camera_3d::<H, _>(&camera, |seen| {
                self.mirror.camera_3d(world, seen)
            });
        }
        fields.camera.read(|camera| match camera {
            Some(camera) => {
                let placed = self.mirror.camera(world, &script_camera::<H>(camera));
                within_limits::<H>(world, camera, placed)
            }
            None => Camera::default(),
        })
    }
}

/// `placed`, the engine's view from the script's `camera`, moved to stay
/// within the camera's limits.
fn within_limits<H: Host>(world: &World, camera: &H::Camera2D, mut placed: Camera) -> Camera {
    let [x, y] = star_script_runtime::cameras::view_center(
        H::camera_2d(camera),
        [placed.position.x, placed.position.y],
        shown_per_view_height(world),
    );
    placed.position.x = x;
    placed.position.y = y;
    placed.target.x = x;
    placed.target.y = y;
    placed
}

/// The width and height of the world the game's window shows for each unit
/// of a 2D camera's view height; `None` while it is empty (minimized).
// Pixel dimensions are far below 2^24, so converting them to `f32` is exact.
#[allow(clippy::cast_precision_loss)]
fn shown_per_view_height(world: &World) -> Option<[f32; 2]> {
    let window = world.window_size();
    world
        .screen_fit()
        .shown_per_view_height(window.width as f32, window.height as f32)
        .map(|shown| [shown.x, shown.y])
}
