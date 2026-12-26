//! Drawing an open scene in the view: where each node ends up, what it
//! shows, and a mark on the node selected.

use std::sync::Arc;

use star_engine::MeshFile;
use star_engine::prelude::{
    Affine2, AmbientLight, Camera, Color, DirectionalLight, Frame, GlobalTransform2D,
    GlobalTransform3D, LightShadow, MAX_LIGHTS, Mat4, Material, Mesh3dId, MeshId, MeshShape,
    SceneOutline, ScreenFit, SpriteNode, TextureFilter, TextureId, TextureRegion, Vec2, Vec3,
    Vertex,
};
use star_engine::star_assets::AssetPath;
use star_engine::star_render::PixelRegion;
use star_engine::star_scene::{
    Bone2dNode, Camera2dNode, Camera3dNode, CameraLimits, CameraProjection, Light2dNode, LightNode,
    NodeOutline, SpriteOutline,
};
use star_engine::star_scene::{ModelDrawing, ShownModel, SpriteLook, shaped_by_sprite};

use super::body_drawing::{BodyMarks, draw_body_2d, draw_body_3d};

/// Lights scenes that have none of their own, so their meshes can be
/// seen: a sun from above and in front, and a soft ambient light.
const PREVIEW_SUN_DIRECTION: Vec3 = Vec3::new(-0.4, -1.0, -0.6);
const PREVIEW_SUN_INTENSITY: f32 = 2.0;
const PREVIEW_AMBIENT_INTENSITY: f32 = 0.3;
/// How far the mark of a selected sprite stands out of its edges, in
/// world units, so the sprite (drawn over lines) does not hide it.
const SPRITE_MARK_MARGIN: f32 = 0.05;
/// How big the mark of a selected node that shows nothing is, in world
/// units.
pub(super) const POINT_MARK_SIZE: f32 = 0.5;
/// How thick the mark of a selected plane is, so its box is visible.
const PLANE_MARK_THICKNESS: f32 = 0.02;
/// How far from a 3D camera the base of the pyramid it sees is drawn, in
/// world units.
const CAMERA_PYRAMID_DEPTH: f32 = 1.0;
/// How far from the middle of a 2D camera's view its limits are drawn
/// towards the sides it is free on, in sizes of the view.
const FREE_SIDE_REACH: f32 = 1.5;

/// The screen the game's cameras are seen on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GameScreen {
    /// Its width over its height.
    pub(crate) aspect: f32,
    /// How the game adapts to it.
    pub(crate) fit: ScreenFit,
}

impl GameScreen {
    /// The width over the height of the part of it the game is shown
    /// in: all of it, or with bars the game's shape.
    pub(crate) fn shown_aspect(self) -> f32 {
        self.fit
            .shown_area(self.aspect, 1.0)
            .aspect_ratio()
            .unwrap_or(self.aspect)
    }

    /// How many times the height of a camera's view it shows: more than
    /// once if it is taller than the game's and the game keeps its width.
    fn view_scale(self) -> f32 {
        self.fit.view_scale(self.shown_aspect())
    }
}

/// What the drawing needs from the GPU: the textures of image files and
/// the meshes of shapes, made once each. `None` if they cannot be made;
/// the node is then drawn without them.
pub(crate) trait SceneGpu {
    fn texture(&mut self, path: &AssetPath, filter: TextureFilter) -> Option<TextureId>;
    /// The texture of the image at `path` on a 3D surface, drawn with
    /// `filter` and made as the image's settings say.
    fn surface_texture(&mut self, path: &AssetPath, filter: TextureFilter) -> Option<TextureId>;
    /// Width and height in pixels of `texture`, given by [`Self::texture`].
    fn texture_size(&self, texture: TextureId) -> Option<[u32; 2]>;
    /// The rectangle of the slice called `slice` of the image at `image`,
    /// as its settings say now.
    fn slice_region(&mut self, image: &AssetPath, slice: &str) -> Option<PixelRegion>;
    fn mesh(&mut self, unit: MeshShape) -> Option<Mesh3dId>;
    /// The 3D model of `file`, read and uploaded once.
    fn model(&mut self, file: &AssetPath) -> Option<Arc<ShownModel>>;
}

/// The line meshes that mark the node selected, made once by the view.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Marks {
    /// A square from `(0, 0)` to `(1, 1)`, on the XY plane.
    pub(crate) square: MeshId,
    /// A cube from `-0.5` to `0.5` on every axis.
    pub(crate) cube: MeshId,
    /// Three segments from `-0.5` to `0.5` along each axis.
    pub(crate) cross: MeshId,
    /// A square from `(-0.5, -0.5)` to `(0.5, 0.5)`, on the XY plane, in
    /// the color of cameras: what a 2D camera shows.
    pub(crate) view: MeshId,
    /// As [`Self::view`], fainter: the dead zone of a 2D camera.
    pub(crate) zone: MeshId,
    /// A segment from `(0, 0)` to `(1, 0)`, in the color of limits: a side
    /// the view of a 2D camera never goes past.
    pub(crate) limit: MeshId,
    /// A pyramid from `(0, 0, 0)` to a base from `(-1, -1, -1)` to
    /// `(1, 1, -1)`, in the color of cameras: what a 3D camera sees.
    pub(crate) pyramid: MeshId,
    /// A cone from `(0, 0, 0)` to a circle of radius 1 at `z = -1`, in the
    /// color of lights: what a spot lights.
    pub(crate) cone: MeshId,
    /// A circle of radius 1 around the origin, on the XY plane, in the
    /// color of lights: how far a 2D light reaches.
    pub(crate) reach: MeshId,
    /// A segment from `(0, 0)` to `(1, 0)`, in the color of lights: an
    /// edge of the cone of a 2D spot.
    pub(crate) ray: MeshId,
    /// A thin diamond from `(0, 0)` to `(1, 0)`, in the color of bones: a
    /// bone one unit long.
    pub(crate) bone: MeshId,
    /// The meshes of the shapes of bodies.
    pub(crate) bodies: BodyMarks,
}

/// Adds to `frame` what the nodes of `outline` show, where the game would
/// show them, what their cameras see (on `screen`) and their spots light,
/// the shapes of their bodies, and the mark of the node `selected`.
pub(crate) fn draw_scene(
    outline: &SceneOutline,
    selected: Option<usize>,
    gpu: &mut impl SceneGpu,
    marks: Marks,
    screen: GameScreen,
    frame: &mut Frame,
) {
    let nodes = outline.nodes();
    let places = places(nodes);
    if !draw_shown(nodes, &places, gpu, frame) {
        light_for_preview(frame);
    }
    for (node, place) in nodes.iter().zip(&places) {
        if let (Some(body), Some(global)) = (&node.body, place.flat) {
            let body = node.sprite.as_ref().map_or(*body, |sprite| {
                shaped_by_sprite(
                    *body,
                    SpriteLook {
                        texture: sprite.texture.as_str(),
                        size: sprite.size,
                        anchor: sprite.anchor,
                    },
                )
            });
            draw_body_2d(&body, global, &marks.bodies, frame);
        }
        if let (Some(body), Some(global)) = (&node.body_3d, place.solid) {
            draw_body_3d(body, global, &marks.bodies, frame);
        }
        // Not lit by them: the 2D ambient light is set by the game's code,
        // which the editor cannot know, so only their reach is drawn.
        if let (Some(light), Some(global)) = (node.light_2d, place.flat) {
            draw_light_2d_reach(light, global, marks, frame);
        }
        if let (Some(camera), Some(global)) = (&node.camera, place.flat) {
            draw_camera_2d(camera, global, marks, screen, frame);
        }
        if let (Some(bone), Some(global)) = (node.bone, place.flat) {
            draw_bone(bone, global, marks, frame);
        }
        if let (Some(camera), Some(global)) = (&node.camera_3d, place.solid) {
            draw_camera_3d(camera, global, marks, screen, frame);
        }
        if let (Some(LightNode::Spot { range, angle, .. }), Some(global)) =
            (node.light, place.solid)
        {
            draw_spot_cone(range, angle, global, marks, frame);
        }
    }
    let selected = selected.and_then(|index| Some((nodes.get(index)?, places.get(index)?)));
    if let Some((node, place)) = selected {
        mark(node, place, marks, frame);
    }
}

/// Adds to `frame` what the game shows of the nodes of `outline`, as it
/// shows them before its code changes anything: its sprites, meshes and
/// lights, on a black background, with no ambient light in 3D and a white
/// one in 2D.
pub(crate) fn draw_game_view(outline: &SceneOutline, gpu: &mut impl SceneGpu, frame: &mut Frame) {
    let nodes = outline.nodes();
    let places = places(nodes);
    frame.set_clear_color(Color::BLACK);
    frame.set_ambient_light(AmbientLight::new(Color::BLACK, 0.0));
    frame.set_ambient_light_2d(AmbientLight::FULL);
    draw_shown(nodes, &places, gpu, frame);
    for (node, place) in nodes.iter().zip(&places).filter(|(_, place)| place.shown) {
        if let (Some(light), Some(global)) = (node.light_2d, place.flat)
            && frame.lights_2d().len() < MAX_LIGHTS
        {
            frame.add_light_2d(light.to_light(GlobalTransform2D::from_affine(global)));
        }
    }
}

/// Adds to `frame` the sprites and meshes of `nodes` that are shown,
/// placed at `places`, and the lights of their 3D nodes. Returns whether any light was added.
fn draw_shown(
    nodes: &[NodeOutline],
    places: &[Place],
    gpu: &mut impl SceneGpu,
    frame: &mut Frame,
) -> bool {
    let mut lit = false;
    for (node, place) in nodes.iter().zip(places).filter(|(_, place)| place.shown) {
        if let (Some(sprite), Some(global)) = (&node.sprite, place.flat) {
            draw_sprite(sprite, global, gpu, frame);
        }
        if let Some(global) = place.solid {
            draw_mesh(node, global, gpu, frame);
            draw_model(node, global, gpu, frame);
            if let Some(light) = node.light
                && frame.lights().len() < MAX_LIGHTS
            {
                frame.add_light(light.to_light(GlobalTransform3D::from_matrix(global)));
                lit = true;
            }
        }
    }
    lit
}

/// The camera to preview in `outline`: the node `selected` if it is a
/// camera, or else the scene's main camera, seen on `screen`. With the
/// node's position.
pub(crate) fn preview_camera(
    outline: &SceneOutline,
    selected: Option<usize>,
    screen: GameScreen,
) -> Option<(usize, Camera)> {
    let nodes = outline.nodes();
    let is_camera = |index: &usize| {
        nodes
            .get(*index)
            .is_some_and(|node| node.camera.is_some() || node.camera_3d.is_some())
    };
    let index = selected
        .filter(is_camera)
        .or_else(|| outline.main_camera())?;
    let node = nodes.get(index)?;
    let place = places(nodes).get(index).copied()?;
    let camera = match (&node.camera, place.flat, &node.camera_3d, place.solid) {
        (Some(camera), Some(global), _, _) => Camera::centered_2d(
            camera.limits.view_center(
                GlobalTransform2D::from_affine(global).position(),
                view_size_2d(camera, screen),
            ),
            camera.view_height,
        ),
        (_, _, Some(camera), Some(global)) => {
            Camera::along_transform(global, camera.render_projection())
        }
        _ => return None,
    };
    Some((index, camera))
}

/// Where a node ends up in the world, in 2D and in 3D: only in the spaces
/// it has a transform for, as the engine places nodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    pub(super) flat: Option<Affine2>,
    pub(super) solid: Option<Mat4>,
    /// Whether the game draws it: neither it nor its ancestors are hidden.
    pub(super) shown: bool,
}

/// The place of every node.
pub(super) fn places(nodes: &[NodeOutline]) -> Vec<Place> {
    let handed = handed_down(nodes);
    let mut places: Vec<Place> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let (parent_flat, parent_solid) = parent_place(node, &handed);
        // Parents come first in a scene, so theirs is already known.
        let parent_shown = node
            .parent
            .and_then(|parent| places.get(parent))
            .is_none_or(|parent| parent.shown);
        places.push(Place {
            flat: node
                .transform
                .map(|transform| parent_flat * transform.to_affine()),
            solid: node
                .transform_3d
                .map(|transform| parent_solid * transform.to_mat4()),
            shown: parent_shown && node.visible,
        });
    }
    places
}

/// Where every node places its children, in 2D and in 3D. Parents come
/// first in a scene, so one pass finds them all; a node without a
/// transform passes its parent's on.
pub(super) fn handed_down(nodes: &[NodeOutline]) -> Vec<(Affine2, Mat4)> {
    let mut handed: Vec<(Affine2, Mat4)> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let (parent_flat, parent_solid) = parent_place(node, &handed);
        handed.push((
            node.transform
                .map_or(parent_flat, |transform| parent_flat * transform.to_affine()),
            node.transform_3d
                .map_or(parent_solid, |transform| parent_solid * transform.to_mat4()),
        ));
    }
    handed
}

/// Where the parent of `node` places it, from what [`handed_down`] found.
pub(super) fn parent_place(node: &NodeOutline, handed: &[(Affine2, Mat4)]) -> (Affine2, Mat4) {
    node.parent
        .and_then(|parent| handed.get(parent).copied())
        .unwrap_or((Affine2::IDENTITY, Mat4::IDENTITY))
}

fn draw_sprite(
    sprite: &SpriteOutline,
    global: Affine2,
    gpu: &mut impl SceneGpu,
    frame: &mut Frame,
) {
    let Some(texture) = gpu.texture(&sprite.texture, sprite.filter) else {
        return;
    };
    let named = sprite
        .slice
        .as_deref()
        .and_then(|slice| gpu.slice_region(&sprite.texture, slice));
    let region = match (named.or(sprite.region), gpu.texture_size(texture)) {
        (Some(region), Some(size)) => region.in_texture(size),
        _ => TextureRegion::FULL,
    };
    let node = SpriteNode::new(texture, sprite.size)
        .with_region(region)
        .with_anchor(sprite.anchor)
        .with_color(sprite.color)
        .with_layer(sprite.layer)
        .with_sheet(sprite.sheet);
    frame.draw_sprite(node.to_sprite(GlobalTransform2D::from_affine(global)));
}

fn draw_mesh(node: &NodeOutline, global: Mat4, gpu: &mut impl SceneGpu, frame: &mut Frame) {
    let Some(outline) = &node.mesh else {
        return;
    };
    let Ok((unit, scale)) = MeshFile::new(outline.shape).unit_shape() else {
        return;
    };
    let Some(mesh) = gpu.mesh(unit) else {
        return;
    };
    let material = Material {
        base_color: outline.color,
        base_color_texture: outline
            .texture
            .as_ref()
            .and_then(|(path, filter)| gpu.surface_texture(path, *filter)),
        metallic: outline.metallic,
        roughness: outline.roughness,
        tiling: outline.tiling,
        offset: outline.offset,
    };
    frame.draw_mesh_3d(mesh, material, global * Mat4::from_scale(scale));
}

/// Every part of the model `node` shows, if it shows one, placed at
/// `global` and at rest: the editor plays no animations.
fn draw_model(node: &NodeOutline, global: Mat4, gpu: &mut impl SceneGpu, frame: &mut Frame) {
    let Some(model) = node.model.as_ref().and_then(|model| gpu.model(&model.file)) else {
        return;
    };
    if let Err(error) = model.draw(global, &[], &mut ModelDrawing::default(), frame) {
        log::warn!("{error}");
    }
}

/// The rectangle a 2D camera placed at `global` shows on `screen`:
/// centered on it (or as close as its limits let it), neither turned nor
/// scaled, as the game shows it. With its limits and, if it follows a
/// node, its dead zone.
fn draw_camera_2d(
    camera: &Camera2dNode,
    global: Affine2,
    marks: Marks,
    screen: GameScreen,
    frame: &mut Frame,
) {
    let position = GlobalTransform2D::from_affine(global).position();
    let view = view_size_2d(camera, screen);
    let center = camera.limits.view_center(position, view);
    frame.draw(marks.view, rectangle(center, view));
    let zone = camera.follow.dead_zone;
    if !camera.follow.target.is_empty() && zone != Vec2::ZERO {
        // Games never use a dead zone larger than the view.
        let zone = Vec2::new(zone.x.min(view.x), zone.y.min(view.y));
        frame.draw(marks.zone, rectangle(position, zone));
    }
    for (start, end) in limit_segments(camera.limits, center, view) {
        frame.draw(marks.limit, segment(start, end));
    }
}

/// Where [`Marks::view`] goes to be `size` around `center`.
fn rectangle(center: Vec2, size: Vec2) -> Mat4 {
    Mat4::from_translation(Vec3::new(center.x, center.y, 0.0))
        * Mat4::from_scale(Vec3::new(size.x, size.y, 1.0))
}

/// Where a segment from `(0, 0)` to `(1, 0)` goes to join `start` and `end`.
fn segment(start: Vec2, end: Vec2) -> Mat4 {
    let along = end - start;
    Mat4::from_translation(Vec3::new(start.x, start.y, 0.0))
        * Mat4::from_rotation_z(along.y.atan2(along.x))
        * Mat4::from_scale(Vec3::new(along.length(), 1.0, 1.0))
}

/// The side of the level each of `limits` marks, from its start to its end.
/// They meet where two do; on free sides they go on past a view of size
/// `view` around `center`, by as much as it measures.
fn limit_segments(
    limits: CameraLimits,
    center: Vec2,
    view: Vec2,
) -> impl Iterator<Item = (Vec2, Vec2)> {
    let (low, high) = (
        center - view * FREE_SIDE_REACH,
        center + view * FREE_SIDE_REACH,
    );
    let (left, right) = (limits.left.unwrap_or(low.x), limits.right.unwrap_or(high.x));
    let (bottom, top) = (limits.bottom.unwrap_or(low.y), limits.top.unwrap_or(high.y));
    let upright = [limits.left, limits.right]
        .into_iter()
        .flatten()
        .map(move |x| (Vec2::new(x, bottom), Vec2::new(x, top)));
    let level = [limits.bottom, limits.top]
        .into_iter()
        .flatten()
        .map(move |y| (Vec2::new(left, y), Vec2::new(right, y)));
    upright.chain(level)
}

/// The width and height of the world a 2D camera shows on `screen`.
fn view_size_2d(camera: &Camera2dNode, screen: GameScreen) -> Vec2 {
    let height = camera.view_height * screen.view_scale();
    Vec2::new(height * screen.shown_aspect(), height)
}

/// What a 3D camera placed at `global` sees on `screen`, drawn with the
/// mark [`camera_3d_mark`] chooses.
fn draw_camera_3d(
    camera: &Camera3dNode,
    global: Mat4,
    marks: Marks,
    screen: GameScreen,
    frame: &mut Frame,
) {
    let (mesh, transform) = camera_3d_mark(camera, global, marks, screen);
    frame.draw(mesh, transform);
}

/// The mark of what a 3D camera placed at `global` sees on `screen`, and
/// where it goes: in perspective, the pyramid it sees a little way along
/// its -z; in the parallel projections, which see as far behind them as in
/// front, the rectangle it frames around itself. Turned as it is, but not
/// scaled, as the game sees it.
fn camera_3d_mark(
    camera: &Camera3dNode,
    global: Mat4,
    marks: Marks,
    screen: GameScreen,
) -> (MeshId, Mat4) {
    let place = without_scale(global);
    if camera.projection != CameraProjection::Perspective {
        let height = camera.size * screen.view_scale();
        let size = Vec3::new(height * screen.shown_aspect(), height, 1.0);
        return (marks.view, place * Mat4::from_scale(size));
    }
    let half_height = (camera.fov / 2.0).tan() * CAMERA_PYRAMID_DEPTH * screen.view_scale();
    let size = Vec3::new(
        half_height * screen.shown_aspect(),
        half_height,
        CAMERA_PYRAMID_DEPTH,
    );
    (marks.pyramid, place * Mat4::from_scale(size))
}

/// A bone placed at `global`, from its place along its rotation, as long
/// as it is (scaled as its node is).
fn draw_bone(bone: Bone2dNode, global: Affine2, marks: Marks, frame: &mut Frame) {
    let global = GlobalTransform2D::from_affine(global);
    let position = global.position();
    let scale = global.scale();
    frame.draw(
        marks.bone,
        Mat4::from_translation(Vec3::new(position.x, position.y, 0.0))
            * Mat4::from_rotation_z(global.rotation())
            * Mat4::from_scale(Vec3::new(bone.length * scale.x, bone.length * scale.y, 1.0)),
    );
}

/// How far a 2D light placed at `global` reaches, and for spots the edges
/// of their cone, along the node's +x axis.
fn draw_light_2d_reach(light: Light2dNode, global: Affine2, marks: Marks, frame: &mut Frame) {
    let global = GlobalTransform2D::from_affine(global);
    let position = global.position();
    let (Light2dNode::Point { range, .. } | Light2dNode::Spot { range, .. }) = light;
    let place = Mat4::from_translation(Vec3::new(position.x, position.y, 0.0));
    let size = Mat4::from_scale(Vec3::new(range, range, 1.0));
    frame.draw(marks.reach, place * size);
    if let Light2dNode::Spot { angle, .. } = light {
        for edge in [angle, -angle] {
            frame.draw(
                marks.ray,
                place * Mat4::from_rotation_z(global.rotation() + edge) * size,
            );
        }
    }
}

/// The cone a spot of `range` and `angle` placed at `global` lights, along
/// its -z: turned as it is, but not scaled, as the game lights it.
fn draw_spot_cone(range: f32, angle: f32, global: Mat4, marks: Marks, frame: &mut Frame) {
    let radius = angle.tan() * range;
    frame.draw(
        marks.cone,
        without_scale(global) * Mat4::from_scale(Vec3::new(radius, radius, range)),
    );
}

/// `matrix` with its axes made one unit long: placed and turned as it is,
/// but not scaled.
pub(super) fn without_scale(matrix: Mat4) -> Mat4 {
    let mut columns = matrix.to_columns();
    for column in columns.iter_mut().take(3) {
        let [x, y, z, _] = *column;
        if let Some(Vec3 { x, y, z }) = Vec3::new(x, y, z).normalized() {
            *column = [x, y, z, 0.0];
        }
    }
    Mat4::from_columns(columns)
}

fn light_for_preview(frame: &mut Frame) {
    frame.set_ambient_light(AmbientLight::new(Color::WHITE, PREVIEW_AMBIENT_INTENSITY));
    frame.add_light(DirectionalLight {
        direction: PREVIEW_SUN_DIRECTION,
        color: Color::WHITE,
        intensity: PREVIEW_SUN_INTENSITY,
        shadow: LightShadow::NONE,
    });
}

/// Marks `node`: the box of what it shows, or a cross where it is.
fn mark(node: &NodeOutline, place: &Place, marks: Marks, frame: &mut Frame) {
    if let Some(global) = place.solid {
        let shape = node
            .mesh
            .as_ref()
            .and_then(|mesh| MeshFile::new(mesh.shape).unit_shape().ok());
        match shape {
            Some((unit, scale)) => {
                let scale = match unit {
                    MeshShape::Plane { .. } => Vec3::new(scale.x, PLANE_MARK_THICKNESS, scale.z),
                    MeshShape::Cube { .. } | MeshShape::Sphere { .. } => scale,
                };
                frame.draw(marks.cube, global * Mat4::from_scale(scale));
            }
            None => frame.draw(
                marks.cross,
                Mat4::from_translation(global.translation())
                    * Mat4::from_scale(Vec3::ONE * POINT_MARK_SIZE),
            ),
        }
    }
    if let Some(global) = place.flat {
        let global = GlobalTransform2D::from_affine(global);
        if let Some(sprite) = &node.sprite {
            frame.draw(marks.square, sprite_mark(sprite, global));
        } else {
            let position = global.position();
            frame.draw(
                marks.cross,
                Mat4::from_translation(Vec3::new(position.x, position.y, 0.0))
                    * Mat4::from_scale(Vec3::ONE * POINT_MARK_SIZE),
            );
        }
    }
}

/// Where the square mark goes around a sprite placed at `global`: over
/// its rectangle, a margin bigger, turned and placed as the sprite is.
fn sprite_mark(sprite: &SpriteOutline, global: GlobalTransform2D) -> Mat4 {
    let scale = global.scale();
    let size = Vec2::new(sprite.size.x * scale.x, sprite.size.y * scale.y);
    let corner = Vec3::new(
        -sprite.anchor.x * size.x - SPRITE_MARK_MARGIN,
        -sprite.anchor.y * size.y - SPRITE_MARK_MARGIN,
        0.0,
    );
    let marked = Vec3::new(
        size.x + 2.0 * SPRITE_MARK_MARGIN,
        size.y + 2.0 * SPRITE_MARK_MARGIN,
        1.0,
    );
    let position = global.position();
    Mat4::from_translation(Vec3::new(position.x, position.y, 0.0))
        * Mat4::from_rotation_z(global.rotation())
        * Mat4::from_translation(corner)
        * Mat4::from_scale(marked)
}

/// The color of the marks: bright, unlike the grid and most sprites.
const MARK_COLOR: Color = Color::rgb(1.0, 0.65, 0.1);

/// The segments of [`Marks::square`].
pub(crate) fn square_lines() -> Vec<Vertex> {
    let corners =
        [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| Vec3::new(x, y, 0.0));
    closed_loop(&corners)
}

/// The segments of [`Marks::cube`].
pub(crate) fn cube_lines() -> Vec<Vertex> {
    let half = 0.5;
    let face = |y: f32| {
        [(-half, -half), (half, -half), (half, half), (-half, half)]
            .map(|(x, z)| Vec3::new(x, y, z))
    };
    let (bottom, top) = (face(-half), face(half));
    let mut lines = closed_loop(&bottom);
    lines.extend(closed_loop(&top));
    for (low, high) in bottom.iter().zip(&top) {
        lines.extend([
            Vertex::new(*low, MARK_COLOR),
            Vertex::new(*high, MARK_COLOR),
        ]);
    }
    lines
}

/// The color of what cameras see: unlike the marks, since a camera can be
/// selected too.
const CAMERA_COLOR: Color = Color::rgb(0.35, 0.8, 0.85);

/// The color of dead zones: that of cameras, fainter.
const ZONE_COLOR: Color = Color::rgb(0.2, 0.45, 0.5);
/// The color of the limits of cameras: unlike what they see, which they
/// often touch.
const LIMIT_COLOR: Color = Color::rgb(0.95, 0.35, 0.55);

/// The segments of [`Marks::view`].
pub(crate) fn view_lines() -> Vec<Vertex> {
    centered_square(CAMERA_COLOR)
}

/// The segments of [`Marks::zone`].
pub(crate) fn zone_lines() -> Vec<Vertex> {
    centered_square(ZONE_COLOR)
}

/// The segments of [`Marks::limit`].
pub(crate) fn limit_lines() -> Vec<Vertex> {
    vec![
        Vertex::new(Vec3::ZERO, LIMIT_COLOR),
        Vertex::new(Vec3::new(1.0, 0.0, 0.0), LIMIT_COLOR),
    ]
}

/// A square one unit wide around the origin, on the XY plane.
fn centered_square(color: Color) -> Vec<Vertex> {
    let half = 0.5;
    let corners = [(-half, -half), (half, -half), (half, half), (-half, half)]
        .map(|(x, y)| Vec3::new(x, y, 0.0));
    colored_loop(&corners, color)
}

/// The segments of [`Marks::pyramid`].
pub(crate) fn pyramid_lines() -> Vec<Vertex> {
    let base =
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Vec3::new(x, y, -1.0));
    let mut lines = colored_loop(&base, CAMERA_COLOR);
    for corner in base {
        lines.extend([
            Vertex::new(Vec3::ZERO, CAMERA_COLOR),
            Vertex::new(corner, CAMERA_COLOR),
        ]);
    }
    lines
}

/// The color of what spots light, like the light icon of the scene's tree.
const LIGHT_COLOR: Color = Color::rgb(0.94, 0.78, 0.31);
/// How many segments make the circle at the end of a spot's cone.
const CONE_SEGMENTS: usize = 32;

/// The segments of [`Marks::cone`].
pub(crate) fn cone_lines() -> Vec<Vertex> {
    #[allow(clippy::cast_precision_loss)]
    let rim = |step: usize| {
        let turn = std::f32::consts::TAU * step as f32 / CONE_SEGMENTS as f32;
        Vec3::new(turn.cos(), turn.sin(), -1.0)
    };
    let corners: Vec<Vec3> = (0..CONE_SEGMENTS).map(rim).collect();
    let mut lines = colored_loop(&corners, LIGHT_COLOR);
    for side in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        lines.extend([
            Vertex::new(Vec3::ZERO, LIGHT_COLOR),
            Vertex::new(Vec3::new(side.0, side.1, -1.0), LIGHT_COLOR),
        ]);
    }
    lines
}

/// The segments of [`Marks::reach`].
pub(crate) fn reach_lines() -> Vec<Vertex> {
    #[allow(clippy::cast_precision_loss)]
    let corners: Vec<Vec3> = (0..CONE_SEGMENTS)
        .map(|step| {
            let turn = std::f32::consts::TAU * step as f32 / CONE_SEGMENTS as f32;
            Vec3::new(turn.cos(), turn.sin(), 0.0)
        })
        .collect();
    colored_loop(&corners, LIGHT_COLOR)
}

/// How wide a bone's diamond is, as a fraction of its length, and how far
/// along it is widest.
const BONE_WIDTH: f32 = 0.12;
const BONE_WIDEST_AT: f32 = 0.2;
const BONE_COLOR: Color = Color::rgb(0.85, 0.85, 0.95);

/// The segments of [`Marks::bone`].
pub(crate) fn bone_lines() -> Vec<Vertex> {
    colored_loop(
        &[
            Vec3::ZERO,
            Vec3::new(BONE_WIDEST_AT, BONE_WIDTH, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(BONE_WIDEST_AT, -BONE_WIDTH, 0.0),
        ],
        BONE_COLOR,
    )
}

/// The segments of [`Marks::ray`].
pub(crate) fn ray_lines() -> Vec<Vertex> {
    vec![
        Vertex::new(Vec3::ZERO, LIGHT_COLOR),
        Vertex::new(Vec3::new(1.0, 0.0, 0.0), LIGHT_COLOR),
    ]
}

/// The segments of [`Marks::cross`].
pub(crate) fn cross_lines() -> Vec<Vertex> {
    let half = 0.5;
    [
        Vec3::new(half, 0.0, 0.0),
        Vec3::new(0.0, half, 0.0),
        Vec3::new(0.0, 0.0, half),
    ]
    .into_iter()
    .flat_map(|end| {
        [
            Vertex::new(end * -1.0, MARK_COLOR),
            Vertex::new(end, MARK_COLOR),
        ]
    })
    .collect()
}

/// Segments joining `corners` in order, and the last to the first.
fn closed_loop(corners: &[Vec3]) -> Vec<Vertex> {
    colored_loop(corners, MARK_COLOR)
}

/// [`closed_loop`] in `color`.
fn colored_loop(corners: &[Vec3], color: Color) -> Vec<Vertex> {
    corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .flat_map(|(from, to)| [Vertex::new(*from, color), Vertex::new(*to, color)])
        .collect()
}

#[cfg(test)]
mod tests {
    use star_engine::prelude::{FitMode, Light, Projection, ShadowResolution};

    use super::*;

    const EPSILON: f32 = 1e-5;

    /// Gives every texture and mesh asked for, counting them, unless the
    /// image is named `missing.png`.
    #[derive(Default)]
    struct FakeGpu {
        textures: usize,
        meshes: Vec<MeshShape>,
    }

    impl SceneGpu for FakeGpu {
        fn texture(&mut self, path: &AssetPath, _filter: TextureFilter) -> Option<TextureId> {
            (path.as_str() != "missing.png").then(|| {
                self.textures += 1;
                TextureId::from_index(self.textures)
            })
        }

        fn surface_texture(
            &mut self,
            path: &AssetPath,
            filter: TextureFilter,
        ) -> Option<TextureId> {
            self.texture(path, filter)
        }

        fn texture_size(&self, _texture: TextureId) -> Option<[u32; 2]> {
            Some([64, 32])
        }

        /// Every image has one slice, `gem`, the right half of its top.
        fn slice_region(&mut self, _image: &AssetPath, slice: &str) -> Option<PixelRegion> {
            (slice == "gem").then_some(PixelRegion::new(32, 0, 32, 16))
        }

        fn mesh(&mut self, unit: MeshShape) -> Option<Mesh3dId> {
            self.meshes.push(unit);
            Some(Mesh3dId::from_index(self.meshes.len()))
        }

        fn model(&mut self, file: &AssetPath) -> Option<Arc<ShownModel>> {
            let part = star_engine::star_render::ModelMeshPart {
                mesh: Mesh3dId::from_index(0),
                material: Material::default(),
                transform: Mat4::IDENTITY,
                skinned: false,
            };
            (file.as_str() == "knight.glb").then(|| {
                Arc::new(ShownModel {
                    parts: vec![part, part],
                    skeleton: None,
                    animations: Vec::new(),
                    collision: None,
                })
            })
        }
    }

    /// The screen the scenes are drawn for: 16:9, the game's.
    const WIDE: GameScreen = GameScreen {
        aspect: 16.0 / 9.0,
        fit: ScreenFit::new(FitMode::KeepHeight, (16, 9)),
    };

    const MARKS: Marks = Marks {
        square: MeshId::from_index(0),
        cube: MeshId::from_index(1),
        cross: MeshId::from_index(2),
        view: MeshId::from_index(3),
        zone: MeshId::from_index(9),
        limit: MeshId::from_index(10),
        pyramid: MeshId::from_index(4),
        cone: MeshId::from_index(5),
        reach: MeshId::from_index(6),
        ray: MeshId::from_index(7),
        bone: MeshId::from_index(8),
        bodies: super::super::body_drawing::TEST_MARKS,
    };

    fn outline(text: &str) -> SceneOutline {
        SceneOutline::from_text(&format!("format = 1\n{text}")).unwrap()
    }

    fn draw(outline: &SceneOutline, selected: Option<usize>) -> (Frame, FakeGpu) {
        let mut frame = Frame::new();
        let mut gpu = FakeGpu::default();
        draw_scene(outline, selected, &mut gpu, MARKS, WIDE, &mut frame);
        (frame, gpu)
    }

    const SOLAR: &str = "[[node]]\nname = \"Sun\"\nposition = [1.0, 0.0]\nscale = [2.0, 2.0]\n\
        [[node]]\nname = \"Planet\"\nparent = 0\nposition = [3.0, 0.0]\n\
        [node.sprite]\ntexture = \"disc.png\"\nsize = [1.0, 1.0]\n\
        [[node]]\nname = \"Lost\"\nparent = 0\nposition = [0.0, 0.0]\n\
        [node.sprite]\ntexture = \"missing.png\"\nsize = [1.0, 1.0]\n";

    #[test]
    fn sprites_are_drawn_where_their_parents_place_them() {
        let (frame, _) = draw(&outline(SOLAR), None);

        let [planet] = frame.sprites() else {
            panic!("only the sprite whose image loads is drawn");
        };
        assert!((planet.position - Vec2::new(7.0, 0.0)).length() < EPSILON);
        assert!((planet.size - Vec2::new(2.0, 2.0)).length() < EPSILON);
    }

    #[test]
    fn sprites_show_their_region_of_the_image() {
        let scene = outline(
            "[[node]]\nname = \"Coin\"\nposition = [0.0, 0.0]\n\
             [node.sprite]\ntexture = \"items.png\"\nsize = [1.0, 1.0]\nregion = [16, 8, 32, 8]\n",
        );

        let (frame, _) = draw(&scene, None);

        let [coin] = frame.sprites() else {
            panic!("the coin is drawn");
        };
        assert_eq!(coin.region.min, Vec2::new(0.25, 0.25));
        assert_eq!(coin.region.max, Vec2::new(0.75, 0.5));
    }

    #[test]
    fn sprites_show_the_slice_they_name() {
        let scene = outline(
            "[[node]]\nname = \"Gem\"\nposition = [0.0, 0.0]\n\
             [node.sprite]\ntexture = \"items.png\"\nsize = [1.0, 1.0]\n\
             region = [16, 8, 32, 8]\nslice = \"gem\"\n",
        );

        let (frame, _) = draw(&scene, None);

        let [gem] = frame.sprites() else {
            panic!("the gem is drawn");
        };
        assert_eq!(gem.region.min, Vec2::new(0.5, 0.0));
        assert_eq!(gem.region.max, Vec2::new(1.0, 0.5));
    }

    #[test]
    fn hidden_nodes_and_their_children_are_not_drawn() {
        let scene = outline(
            "[[node]]\nname = \"Root\"\nposition = [0.0, 0.0]\n\
             [[node]]\nname = \"Ghost\"\nparent = 0\nposition = [0.0, 0.0]\nvisible = false\n\
             [node.sprite]\ntexture = \"ghost.png\"\nsize = [1.0, 1.0]\n\
             [[node]]\nname = \"Chain\"\nparent = 1\nposition = [0.0, 0.0]\n\
             [node.sprite]\ntexture = \"chain.png\"\nsize = [1.0, 1.0]\n\
             [[node]]\nname = \"Hero\"\nparent = 0\nposition = [0.0, 0.0]\n\
             [node.sprite]\ntexture = \"hero.png\"\nsize = [1.0, 1.0]\n",
        );

        let (frame, gpu) = draw(&scene, None);

        assert_eq!(frame.sprites().len(), 1);
        assert_eq!(gpu.textures, 1);
        let shown: Vec<bool> = places(scene.nodes())
            .iter()
            .map(|place| place.shown)
            .collect();
        assert_eq!(shown, [true, false, false, true]);
    }

    #[test]
    fn nodes_without_a_transform_pass_their_parents_place_on() {
        let scene = outline(
            "[[node]]\nname = \"Root\"\nposition = [2.0, 0.0]\n\
             [[node]]\nname = \"Group\"\nparent = 0\n\
             [[node]]\nname = \"Leaf\"\nparent = 1\nposition = [1.0, 0.0]\n",
        );

        let places = places(scene.nodes());

        assert_eq!(places[1].flat, None);
        let leaf = GlobalTransform2D::from_affine(places[2].flat.unwrap());
        assert!((leaf.position() - Vec2::new(3.0, 0.0)).length() < EPSILON);
    }

    #[test]
    fn meshes_are_drawn_from_unit_shapes_and_light_comes_from_the_scene() {
        let mesh = "[[node]]\nname = \"Box\"\n[node.transform_3d]\n\
                    [node.mesh]\nshape = \"cube\"\nsize = [2.0, 1.0, 1.0]\n";
        let lamp = "[[node]]\nname = \"Lamp\"\nparent = 0\n[node.transform_3d]\n\
                    [node.light]\nkind = \"point\"\nrange = 5.0\n";

        let (dark, gpu) = draw(&outline(mesh), None);
        let (lit, _) = draw(&outline(&format!("{mesh}{lamp}")), None);

        assert_eq!(dark.mesh_3d_count(), 1);
        assert_eq!(gpu.meshes, [MeshShape::Cube { size: Vec3::ONE }]);
        assert_eq!(dark.lights().len(), 1, "a preview sun lights it");
        assert!(dark.ambient_light().intensity > 0.0);
        assert_eq!(lit.lights().len(), 1, "only the scene's lamp");
        assert!(matches!(
            lit.lights()[0],
            star_engine::prelude::Light::Point(_)
        ));
    }

    #[test]
    fn only_the_node_selected_is_marked() {
        let scene = outline(SOLAR);

        let (unmarked, _) = draw(&scene, None);
        let (sprite, _) = draw(&scene, Some(1));
        let (point, _) = draw(&scene, Some(0));

        assert_eq!(unmarked.draw_count(), 0);
        assert_eq!(sprite.draw_count(), 1);
        assert_eq!(point.draw_count(), 1);
    }

    #[test]
    fn mark_meshes_are_segments() {
        for lines in [
            square_lines(),
            cube_lines(),
            cross_lines(),
            view_lines(),
            pyramid_lines(),
            cone_lines(),
            reach_lines(),
            ray_lines(),
        ] {
            assert!(!lines.is_empty() && lines.len() % 2 == 0);
        }
        assert_eq!(cube_lines().len(), 2 * 12);
        assert_eq!(pyramid_lines().len(), 2 * 8);
    }

    #[test]
    fn cameras_show_what_they_see_whether_selected_or_not() {
        let cameras = "[[node]]\nname = \"Level\"\nposition = [0.0, 0.0]\n\
                       [[node]]\nname = \"Eye\"\nparent = 0\nposition = [1.0, 0.0]\n[node.camera]\n\
                       [[node]]\nname = \"Eye3D\"\nparent = 0\n[node.transform_3d]\n[node.camera_3d]\n\
                       [[node]]\nname = \"Lost\"\nparent = 0\n[node.camera_3d]\n";

        let (frame, _) = draw(&outline(cameras), None);

        assert_eq!(
            frame.draw_count(),
            2,
            "a camera without its transform shows nothing"
        );
    }

    #[test]
    fn the_preview_sees_from_the_camera_selected_or_else_the_main_one() {
        let cameras = "[[node]]\nname = \"Level\"\nposition = [0.0, 0.0]\n\
                       [[node]]\nname = \"Eye\"\nparent = 0\nposition = [1.0, 2.0]\n\
                       [node.camera]\nview_height = 4.0\n\
                       [[node]]\nname = \"Main\"\nparent = 0\nposition = [5.0, 0.0]\n\
                       [node.camera]\nmain = true\n";
        let scene = outline(cameras);

        let (selected, eye) = preview_camera(&scene, Some(1), WIDE).unwrap();
        let (main, _) = preview_camera(&scene, Some(0), WIDE).unwrap();

        assert_eq!((selected, main), (1, 2));
        assert_eq!(eye.target, Vec3::new(1.0, 2.0, 0.0));
        assert_eq!(preview_camera(&outline(SOLAR), Some(1), WIDE), None);
    }

    #[test]
    fn the_game_view_shows_no_marks_and_lights_only_with_the_scene() {
        let scene = outline(&format!(
            "{SOLAR}[[node]]\nname = \"Torch\"\nparent = 0\nposition = [0.0, 0.0]\n\
             [node.light_2d]\nkind = \"point\"\nrange = 2.0\n\
             [[node]]\nname = \"Box\"\nparent = 0\n[node.transform_3d]\n\
             [node.mesh]\nshape = \"cube\"\nsize = [1.0, 1.0, 1.0]\n"
        ));
        let mut frame = Frame::new();

        draw_game_view(&scene, &mut FakeGpu::default(), &mut frame);

        assert_eq!(frame.draw_count(), 0);
        assert_eq!(frame.sprites().len(), 1);
        assert_eq!(frame.mesh_3d_count(), 1);
        assert_eq!(frame.lights_2d().len(), 1);
        assert!(frame.lights().is_empty(), "no preview sun");
        assert!(frame.ambient_light().intensity.abs() < EPSILON);
    }

    #[test]
    fn scene_lights_cast_their_shadows_in_the_view() {
        let lamp = "[[node]]\nname = \"Lamp\"\n[node.transform_3d]\n\
                    [node.light]\nkind = \"point\"\nrange = 4.0\n\
                    shadows = true\nshadow_resolution = 512\n";

        let (frame, _) = draw(&outline(lamp), None);

        let [Light::Point(lamp)] = frame.lights() else {
            panic!("the lamp shines alone: {:?}", frame.lights());
        };
        assert_eq!(lamp.shadow, LightShadow::of(ShadowResolution::Low));
    }

    #[test]
    fn bodies_show_their_shapes_whether_selected_or_not() {
        let bodies = "[[node]]\nname = \"Floor\"\nposition = [0.0, 0.0]\n\
                      [node.body]\nkind = \"static\"\nshape = \"rectangle\"\nsize = [4.0, 1.0]\n\
                      [[node]]\nname = \"Pill\"\nparent = 0\n[node.transform_3d]\n\
                      [node.body_3d]\nshape = \"capsule\"\nheight = 2.0\nradius = 0.5\n";

        let (frame, _) = draw(&outline(bodies), None);

        assert_eq!(
            frame.draw_count(),
            1 + 3,
            "a rectangle, and a capsule's three pieces"
        );
    }

    #[test]
    fn lights_2d_show_their_reach_without_lighting_the_view() {
        let lights = "[[node]]\nname = \"Torch\"\nposition = [0.0, 0.0]\n\
                      [node.light_2d]\nkind = \"point\"\nrange = 3.0\n\
                      [[node]]\nname = \"Beam\"\nparent = 0\nposition = [1.0, 0.0]\n\
                      [node.light_2d]\nkind = \"spot\"\nrange = 3.0\n";

        let (frame, _) = draw(&outline(lights), None);

        assert_eq!(
            frame.draw_count(),
            1 + 3,
            "a circle, and a circle and two edges"
        );
        assert_eq!(frame.lights_2d(), []);
    }

    #[test]
    fn models_draw_every_part_of_them() {
        let models = "[[node]]\nname = \"Knight\"\n[node.transform_3d]\n\
                      [node.model]\nfile = \"knight.glb\"\n\
                      [[node]]\nname = \"Ghost\"\nparent = 0\n[node.transform_3d]\n\
                      [node.model]\nfile = \"missing.glb\"\n";

        let (frame, _) = draw(&outline(models), None);

        assert_eq!(
            frame.mesh_3d_count(),
            2,
            "the knight's two parts, and nothing for the missing one"
        );
    }

    #[test]
    fn bones_are_drawn_along_their_rotation() {
        let bones = "[[node]]\nname = \"Arm\"\nposition = [0.0, 0.0]\n\
                     [node.bone]\nlength = 2.0\n\
                     [[node]]\nname = \"Hand\"\nparent = 0\nposition = [2.0, 0.0]\n\
                     [node.bone]\n";

        let (frame, _) = draw(&outline(bones), None);

        assert_eq!(frame.draw_count(), 2, "one diamond for each bone");
    }

    #[test]
    fn spots_show_the_cone_they_light() {
        let spot = "[[node]]\nname = \"Lamp\"\n[node.transform_3d]\n\
                    [node.light]\nkind = \"spot\"\nrange = 5.0\n";

        let (frame, _) = draw(&outline(spot), None);

        assert_eq!(frame.draw_count(), 1);
        assert!(matches!(
            frame.lights()[0],
            star_engine::prelude::Light::Spot(_)
        ));
    }

    #[test]
    fn cameras_2d_show_as_much_width_as_the_screen_has() {
        let camera = Camera2dNode {
            view_height: 9.0,
            ..Camera2dNode::default()
        };

        let upright = GameScreen {
            aspect: 9.0 / 16.0,
            ..WIDE
        };

        assert_eq!(view_size_2d(&camera, WIDE), Vec2::new(16.0, 9.0));
        assert_eq!(view_size_2d(&camera, upright), Vec2::new(81.0 / 16.0, 9.0));
    }

    #[test]
    fn cameras_2d_of_games_that_keep_their_width_show_it_on_any_screen() {
        let camera = Camera2dNode {
            view_height: 9.0,
            ..Camera2dNode::default()
        };
        let screen = GameScreen {
            aspect: 4.0 / 3.0,
            fit: ScreenFit::new(FitMode::KeepWidth, (16, 9)),
        };

        let size = view_size_2d(&camera, screen);

        assert!((size.x - 16.0).abs() < 1e-4);
        assert!((size.y - 12.0).abs() < 1e-4);
    }

    #[test]
    fn cameras_2d_of_games_with_bars_show_the_game_s_view_on_any_screen() {
        let camera = Camera2dNode {
            view_height: 9.0,
            ..Camera2dNode::default()
        };
        let screen = GameScreen {
            aspect: 4.0 / 3.0,
            fit: ScreenFit::new(FitMode::Bars, (16, 9)),
        };

        let size = view_size_2d(&camera, screen);

        assert!((size.x - 16.0).abs() < 1e-4);
        assert!((size.y - 9.0).abs() < 1e-4);
    }

    #[test]
    fn cameras_2d_show_their_dead_zone_and_their_limits() {
        let camera = |settings: &str| {
            let scene = outline(&format!(
                "[[node]]\nname = \"Eye\"\nposition = [0.0, 0.0]\n[node.camera]\n{settings}"
            ));
            draw(&scene, None).0.draw_count()
        };

        assert_eq!(camera(""), 1);
        assert_eq!(camera("dead_zone_width = 1.0\n"), 1, "it follows nothing");
        assert_eq!(camera("follow = \"Hero\"\n"), 1);
        assert_eq!(camera("follow = \"Hero\"\ndead_zone_width = 1.0\n"), 2);
        assert_eq!(camera("limit_left = -9.0\nlimit_top = 9.0\n"), 3);
    }

    #[test]
    fn limits_meet_and_go_on_past_the_view_on_free_sides() {
        let limits = CameraLimits {
            left: Some(-5.0),
            bottom: Some(-2.0),
            top: Some(6.0),
            right: None,
        };

        let segments: Vec<_> = limit_segments(limits, Vec2::ZERO, Vec2::new(4.0, 2.0)).collect();

        assert_eq!(
            segments,
            [
                (Vec2::new(-5.0, -2.0), Vec2::new(-5.0, 6.0)),
                (Vec2::new(-5.0, -2.0), Vec2::new(6.0, -2.0)),
                (Vec2::new(-5.0, 6.0), Vec2::new(6.0, 6.0)),
            ]
        );
        let (start, end) = segments[0];
        let reached = segment(start, end).transform_point(Vec3::new(1.0, 0.0, 0.0));
        assert!((reached - Vec3::new(-5.0, 6.0, 0.0)).length() < EPSILON);
    }

    #[test]
    fn the_preview_stays_within_the_limits_of_2d_cameras() {
        let scene = outline(
            "[[node]]\nname = \"Eye\"\nposition = [0.0, 0.0]\n\
             [node.camera]\nview_height = 2.0\nlimit_bottom = 0.0\n",
        );

        let (_, eye) = preview_camera(&scene, Some(0), WIDE).unwrap();

        assert!((eye.position.y - 1.0).abs() < EPSILON);
    }

    #[test]
    fn parallel_3d_cameras_show_the_frame_around_them() {
        let flat = Camera3dNode {
            projection: CameraProjection::Orthographic,
            size: 9.0,
            ..Camera3dNode::default()
        };

        let (frame, place) = camera_3d_mark(&flat, Mat4::IDENTITY, MARKS, WIDE);
        let (eye, _) = camera_3d_mark(&Camera3dNode::default(), Mat4::IDENTITY, MARKS, WIDE);

        assert_eq!(frame, MARKS.view);
        let corner = place.transform_point(Vec3::new(0.5, 0.5, 0.0));
        assert!((corner - Vec3::new(8.0, 4.5, 0.0)).length() < EPSILON);
        assert_eq!(eye, MARKS.pyramid);
    }

    #[test]
    fn the_preview_sees_from_3d_cameras_as_they_project() {
        let scene = outline(
            "[[node]]\nname = \"Eye\"\n[node.transform_3d]\n\
             [node.camera_3d]\nprojection = \"orthographic\"\nsize = 4.0\n",
        );

        let (_, eye) = preview_camera(&scene, Some(0), WIDE).unwrap();

        assert!(matches!(
            eye.projection,
            Projection::Parallel { view_height, .. } if (view_height - 4.0).abs() < EPSILON
        ));
    }

    #[test]
    fn cameras_are_drawn_turned_but_not_scaled() {
        let turned = Mat4::from_rotation_y(1.0);
        let scaled = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0))
            * turned
            * Mat4::from_scale(Vec3::new(2.0, 3.0, 4.0));

        let point = without_scale(scaled).transform_point(Vec3::new(0.0, 0.0, -1.0));

        let expected = Vec3::new(1.0, 2.0, 3.0) + turned.transform_point(Vec3::new(0.0, 0.0, -1.0));
        assert!((point - expected).length() < EPSILON);
    }
}
