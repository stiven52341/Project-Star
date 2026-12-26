//! What StarScript's 3D nodes show, as the generated game describes them to
//! [`ScriptNodes`](crate::script_nodes::ScriptNodes): the meshes of `Mesh`,
//! the light of `Light` and the view of `Camera3D`.
//!
//! As with bodies, shapes, kinds of light and projections are words, and a `Mesh` keeps
//! the sizes of every shape; only those of its shape are used.

use star_core::{EngineError, EngineResult};
use star_math::{Quat, Vec2, Vec3};
use star_render::{
    Color, DEFAULT_SPHERE_RINGS, DEFAULT_SPHERE_SEGMENTS, DEFAULT_SPOT_ANGLE, DEFAULT_SPOT_BLEND,
    LightShadow, MAX_SPOT_ANGLE, MeshShape, Projection, ShadowResolution, TextureFilter,
};
use star_scene::{Camera3dNode, CameraProjection, Light2dNode, LightNode, MeshOutline};

use crate::script_body::{DEFAULT_RADIUS, DEFAULT_SIZE, SPHERE};

/// How StarScript names cubes (boxes, of any size).
pub const CUBE: &str = "cube";
/// How StarScript names planes: flat, facing up.
pub const PLANE: &str = "plane";
/// How StarScript names directional lights.
pub const DIRECTIONAL: &str = "directional";
/// How StarScript names point lights.
pub const POINT: &str = "point";
/// How StarScript names spot lights.
pub const SPOT: &str = "spot";

/// How far a script light reaches when its kind gives no range.
pub const DEFAULT_RANGE: f32 = 10.0;

/// The narrowest view a script camera shows, in radians: a zero, negative
/// or not-a-number field of view shows nothing.
const MIN_FIELD_OF_VIEW: f32 = 0.01;
/// The widest view a script camera shows, in radians: just under half a
/// turn, where the view turns inside out.
const MAX_FIELD_OF_VIEW: f32 = 3.1;
/// The least a script camera shows in the parallel projections, in world
/// units: a zero, negative or not-a-number size shows nothing.
const MIN_VIEW_SIZE: f32 = 0.01;

/// What a StarScript `Mesh` shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScriptMesh<'a> {
    /// [`CUBE`], [`SPHERE`] or [`PLANE`].
    pub shape: &'a str,
    /// Of cubes and planes, along x.
    pub width: f32,
    /// Of cubes, along y.
    pub height: f32,
    /// Of cubes and planes, along z.
    pub depth: f32,
    /// Of spheres.
    pub radius: f32,
    /// The color of the surface.
    pub color: Color,
    /// How metallic the surface is, from 0 to 1.
    pub metallic: f32,
    /// How rough the surface is, from 0 to 1.
    pub roughness: f32,
    /// Asset path of the image on it, as the script wrote it; empty for
    /// none.
    pub texture: &'a str,
    /// Keeps the image's pixels sharp.
    pub pixelated: bool,
    /// How many times the image fits across the mesh.
    pub tiling: Vec2,
    /// How far the image is moved, after tiling.
    pub offset: Vec2,
}

impl<'a> ScriptMesh<'a> {
    /// The script mesh that a scene's `mesh` describes: how scenes give
    /// meshes to script nodes. The divisions of spheres are not kept.
    #[must_use]
    pub fn from_outline(mesh: &'a MeshOutline) -> Self {
        let (shape, size, radius) = match mesh.shape {
            MeshShape::Cube { size } => (CUBE, size, DEFAULT_RADIUS),
            MeshShape::Plane { size } => (
                PLANE,
                Vec3::new(size.x, DEFAULT_SIZE, size.y),
                DEFAULT_RADIUS,
            ),
            MeshShape::Sphere { radius, .. } => (SPHERE, Vec3::ONE * DEFAULT_SIZE, radius),
        };
        let (texture, filter) = mesh
            .texture
            .as_ref()
            .map_or(("", TextureFilter::Smooth), |(path, filter)| {
                (path.as_str(), *filter)
            });
        Self {
            shape,
            width: size.x,
            height: size.y,
            depth: size.z,
            radius,
            color: mesh.color,
            metallic: mesh.metallic,
            roughness: mesh.roughness,
            texture,
            pixelated: filter == TextureFilter::Pixelated,
            tiling: mesh.tiling,
            offset: mesh.offset,
        }
    }

    /// The shape the mesh shows.
    ///
    /// # Errors
    ///
    /// [`EngineError::Rendering`] if the shape is not a known word.
    pub fn to_shape(&self) -> EngineResult<MeshShape> {
        match self.shape {
            CUBE => Ok(MeshShape::Cube {
                size: Vec3::new(self.width, self.height, self.depth),
            }),
            PLANE => Ok(MeshShape::Plane {
                size: Vec2::new(self.width, self.depth),
            }),
            SPHERE => Ok(MeshShape::Sphere {
                radius: self.radius,
                segments: DEFAULT_SPHERE_SEGMENTS,
                rings: DEFAULT_SPHERE_RINGS,
            }),
            other => Err(EngineError::Rendering(format!(
                "a mesh is a \"{CUBE}\", a \"{SPHERE}\" or a \"{PLANE}\", not a \"{other}\""
            ))),
        }
    }
}

/// What a StarScript `Light` shines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScriptLight<'a> {
    /// [`DIRECTIONAL`] or [`POINT`].
    pub kind: &'a str,
    /// Its color.
    pub color: Color,
    /// How bright it is.
    pub intensity: f32,
    /// How far a point light or a spot reaches.
    pub range: f32,
    /// From a spot's axis to the edge of its cone, in radians.
    pub angle: f32,
    /// How much of a spot's cone fades, from 0 to 1.
    pub blend: f32,
    /// Whether a 3D light casts shadows; `None` follows the project's
    /// (decision 100).
    pub shadows: Option<bool>,
    /// How many texels wide its shadow map is: 512, 1024, 2048 or 4096;
    /// `None` follows the project's.
    pub shadow_resolution: Option<i32>,
}

impl ScriptLight<'static> {
    /// The script light that a scene's `light` describes.
    #[must_use]
    pub fn from_light(light: &LightNode) -> Self {
        let shadow = light.shadow();
        let shadows = shadow.casts;
        let shadow_resolution = shadow.resolution.map(texels_of);
        match *light {
            LightNode::Directional {
                color, intensity, ..
            } => Self {
                kind: DIRECTIONAL,
                color,
                intensity,
                range: DEFAULT_RANGE,
                angle: DEFAULT_SPOT_ANGLE,
                blend: DEFAULT_SPOT_BLEND,
                shadows,
                shadow_resolution,
            },
            LightNode::Point {
                color,
                intensity,
                range,
                ..
            } => Self {
                kind: POINT,
                color,
                intensity,
                range,
                angle: DEFAULT_SPOT_ANGLE,
                blend: DEFAULT_SPOT_BLEND,
                shadows,
                shadow_resolution,
            },
            LightNode::Spot {
                color,
                intensity,
                range,
                angle,
                blend,
                ..
            } => Self {
                kind: SPOT,
                color,
                intensity,
                range,
                angle,
                blend,
                shadows,
                shadow_resolution,
            },
        }
    }
}

impl ScriptLight<'_> {
    /// The light of the node.
    ///
    /// # Errors
    ///
    /// [`EngineError::Rendering`] if the kind is not a known word, or a
    /// spot's angle is not more than 0 and less than a right angle. A
    /// spot's blend is kept from 0 to 1.
    pub fn to_light(&self) -> EngineResult<LightNode> {
        let shadow = self.shadow()?;
        match self.kind {
            DIRECTIONAL => Ok(LightNode::Directional {
                color: self.color,
                intensity: self.intensity,
                shadow,
            }),
            POINT => Ok(LightNode::Point {
                color: self.color,
                intensity: self.intensity,
                range: self.range,
                shadow,
            }),
            SPOT if self.angle > 0.0 && self.angle < MAX_SPOT_ANGLE => Ok(LightNode::Spot {
                color: self.color,
                intensity: self.intensity,
                range: self.range,
                angle: self.angle,
                blend: self.blend.clamp(0.0, 1.0),
                shadow,
            }),
            SPOT => Err(EngineError::Rendering(format!(
                "a spot's angle is more than 0 and less than {MAX_SPOT_ANGLE} radians, not {}",
                self.angle
            ))),
            other => Err(EngineError::Rendering(format!(
                "a light is \"{DIRECTIONAL}\", \"{POINT}\" or \"{SPOT}\", not \"{other}\""
            ))),
        }
    }

    /// The shadow the light asks for: none when `shadows` is `false`,
    /// whatever its resolution says, so a script may choose it before
    /// turning them on; otherwise its own choices, where `None` follows the
    /// project's.
    fn shadow(&self) -> EngineResult<LightShadow> {
        if self.shadows == Some(false) {
            return Ok(LightShadow::NONE);
        }
        let resolution = self
            .shadow_resolution
            .map(|texels| {
                u32::try_from(texels)
                    .ok()
                    .and_then(ShadowResolution::from_texels)
                    .ok_or_else(|| {
                        EngineError::Rendering(format!(
                            "a light's shadow_resolution is 512, 1024, 2048 or 4096, not {texels}"
                        ))
                    })
            })
            .transpose()?;
        Ok(LightShadow {
            casts: self.shadows,
            resolution,
        })
    }
}

impl ScriptLight<'static> {
    /// The script light that a scene's `light_2d` describes.
    #[must_use]
    pub fn from_light_2d(light: &Light2dNode) -> Self {
        match *light {
            Light2dNode::Point {
                color,
                intensity,
                range,
            } => Self {
                kind: POINT,
                color,
                intensity,
                range,
                angle: DEFAULT_SPOT_ANGLE,
                blend: DEFAULT_SPOT_BLEND,
                shadows: None,
                shadow_resolution: None,
            },
            Light2dNode::Spot {
                color,
                intensity,
                range,
                angle,
                blend,
            } => Self {
                kind: SPOT,
                color,
                intensity,
                range,
                angle,
                blend,
                shadows: None,
                shadow_resolution: None,
            },
        }
    }
}

impl ScriptLight<'_> {
    /// The light of a `Light2D` node: a point light or a spot, as a
    /// `Light` is.
    ///
    /// # Errors
    ///
    /// [`EngineError::Rendering`] if it is not a point light or a spot,
    /// or as [`ScriptLight::to_light`] says.
    pub fn to_light_2d(&self) -> EngineResult<Light2dNode> {
        match self.to_light()? {
            LightNode::Point {
                color,
                intensity,
                range,
                ..
            } => Ok(Light2dNode::Point {
                color,
                intensity,
                range,
            }),
            LightNode::Spot {
                color,
                intensity,
                range,
                angle,
                blend,
                ..
            } => Ok(Light2dNode::Spot {
                color,
                intensity,
                range,
                angle,
                blend,
            }),
            LightNode::Directional { .. } => Err(EngineError::Rendering(format!(
                "a 2D light is \"{POINT}\" or \"{SPOT}\", not \"{DIRECTIONAL}\""
            ))),
        }
    }
}

/// How StarScript writes `resolution`: its texels, as an `int`.
fn texels_of(resolution: ShadowResolution) -> i32 {
    // At most 4096: always an `i32`.
    i32::try_from(resolution.texels()).unwrap_or(i32::MAX)
}

/// A StarScript `Camera3D`, as the generated game describes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScriptCamera3D<'a> {
    /// The script object, as in
    /// [`ScriptNode::id`](crate::script_nodes::ScriptNode::id).
    pub id: u64,
    /// Where it is, relative to its parent.
    pub position: Vec3,
    /// How it is turned, relative to its parent: pitch, yaw and roll.
    pub angles: Vec3,
    /// `"perspective"`, `"orthographic"` or `"oblique"`, as
    /// [`CameraProjection::name`] writes them.
    pub projection: &'a str,
    /// Vertical field of view in perspective, in radians.
    pub field_of_view: f32,
    /// World units shown from the bottom to the top in the parallel
    /// projections.
    pub size: f32,
    /// Which way the oblique projection draws depth, in radians.
    pub oblique_angle: f32,
    /// How far the oblique projection moves farther things, for each unit
    /// of depth.
    pub oblique_depth: f32,
}

impl ScriptCamera3D<'_> {
    /// How the renderer projects what the camera sees, with its sizes kept
    /// between what can be shown; a word that names no projection shows
    /// it in perspective, as cameras are made.
    #[must_use]
    pub fn shown_projection(&self) -> Projection {
        let projection = CameraProjection::from_name(self.projection).unwrap_or_default();
        let finite_or_zero = |value: f32| if value.is_finite() { value } else { 0.0 };
        Camera3dNode {
            projection,
            fov: self.shown_field_of_view(),
            size: if self.size.is_nan() {
                MIN_VIEW_SIZE
            } else {
                self.size.max(MIN_VIEW_SIZE)
            },
            oblique_angle: finite_or_zero(self.oblique_angle),
            oblique_depth: finite_or_zero(self.oblique_depth).max(0.0),
            ..Camera3dNode::default()
        }
        .render_projection()
    }

    /// The field of view, kept between what can be shown.
    #[must_use]
    pub fn shown_field_of_view(&self) -> f32 {
        if self.field_of_view.is_nan() {
            MIN_FIELD_OF_VIEW
        } else {
            self.field_of_view
                .clamp(MIN_FIELD_OF_VIEW, MAX_FIELD_OF_VIEW)
        }
    }

    /// How the camera is turned, from its angles.
    #[must_use]
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(self.angles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(shape: &str) -> ScriptMesh<'_> {
        ScriptMesh {
            shape,
            width: 1.0,
            height: 2.0,
            depth: 3.0,
            radius: 0.5,
            color: Color::WHITE,
            metallic: 0.0,
            roughness: 0.5,
            texture: "",
            pixelated: false,
            tiling: Vec2::ONE,
            offset: Vec2::ZERO,
        }
    }

    #[test]
    fn meshes_take_the_sizes_of_their_shape() {
        assert_eq!(
            mesh(CUBE).to_shape().unwrap(),
            MeshShape::Cube {
                size: Vec3::new(1.0, 2.0, 3.0)
            }
        );
        assert_eq!(
            mesh(PLANE).to_shape().unwrap(),
            MeshShape::Plane {
                size: Vec2::new(1.0, 3.0)
            }
        );
        assert!(matches!(
            mesh(SPHERE).to_shape().unwrap(),
            MeshShape::Sphere { radius: 0.5, .. }
        ));
        assert!(matches!(
            mesh("teapot").to_shape(),
            Err(EngineError::Rendering(_))
        ));
    }

    #[test]
    fn scene_meshes_and_lights_read_back_the_same() {
        let outline = MeshOutline {
            shape: MeshShape::Plane {
                size: Vec2::new(4.0, 5.0),
            },
            color: Color::rgb(0.1, 0.2, 0.3),
            metallic: 1.0,
            roughness: 0.3,
            texture: Some((
                star_assets::AssetPath::new("floor.png").unwrap(),
                TextureFilter::Pixelated,
            )),
            tiling: Vec2::new(8.0, 4.0),
            offset: Vec2::new(0.5, 0.25),
        };
        let mesh = ScriptMesh::from_outline(&outline);

        assert_eq!(mesh.to_shape().unwrap(), outline.shape);
        assert_eq!((mesh.texture, mesh.pixelated), ("floor.png", true));
        assert_eq!((mesh.tiling, mesh.offset), (outline.tiling, outline.offset));
        let lamp = LightNode::Point {
            color: Color::WHITE,
            intensity: 2.0,
            range: 3.0,
            shadow: LightShadow::of(ShadowResolution::Ultra),
        };
        assert_eq!(ScriptLight::from_light(&lamp).to_light().unwrap(), lamp);
    }

    #[test]
    fn lights_are_directional_or_point() {
        let light = ScriptLight {
            kind: POINT,
            color: Color::WHITE,
            intensity: 2.0,
            range: 5.0,
            angle: 0.5,
            blend: 3.0,
            shadows: None,
            shadow_resolution: None,
        };

        assert!(matches!(
            light.to_light().unwrap(),
            LightNode::Point { range: 5.0, .. }
        ));
        assert!(matches!(
            ScriptLight {
                kind: DIRECTIONAL,
                ..light
            }
            .to_light()
            .unwrap(),
            LightNode::Directional { .. }
        ));
        assert!(
            ScriptLight {
                kind: "laser",
                ..light
            }
            .to_light()
            .is_err()
        );
        let spot = ScriptLight {
            kind: SPOT,
            ..light
        };
        assert!(matches!(
            spot.to_light().unwrap(),
            LightNode::Spot {
                angle: 0.5,
                blend: 1.0,
                ..
            }
        ));
        assert!(ScriptLight { angle: 2.0, ..spot }.to_light().is_err());
    }

    #[test]
    fn lights_cast_the_shadows_their_scripts_ask_for() {
        let sun = ScriptLight {
            kind: DIRECTIONAL,
            color: Color::WHITE,
            intensity: 1.0,
            range: DEFAULT_RANGE,
            angle: DEFAULT_SPOT_ANGLE,
            blend: DEFAULT_SPOT_BLEND,
            shadows: Some(true),
            shadow_resolution: Some(2048),
        };

        let cast = sun.to_light().unwrap();

        assert_eq!(cast.shadow(), LightShadow::of(ShadowResolution::High));
        assert_eq!(ScriptLight::from_light(&cast), sun);
        let unlit = ScriptLight {
            shadows: Some(false),
            shadow_resolution: Some(7),
            ..sun
        };
        assert_eq!(
            unlit.to_light().unwrap().shadow(),
            LightShadow::NONE,
            "chosen before turned on"
        );
        let following = ScriptLight {
            shadows: None,
            shadow_resolution: None,
            ..sun
        };
        let followed = following.to_light().unwrap();
        assert_eq!(followed.shadow(), LightShadow::PROJECT);
        assert_eq!(ScriptLight::from_light(&followed), following);
        for broken in [1000, -1] {
            for shadows in [Some(true), None] {
                let error = ScriptLight {
                    shadows,
                    shadow_resolution: Some(broken),
                    ..sun
                }
                .to_light();
                assert!(matches!(error, Err(EngineError::Rendering(_))), "{broken}");
            }
        }
    }

    #[test]
    fn lights_2d_are_points_or_spots() {
        let lamp = Light2dNode::Point {
            color: Color::WHITE,
            intensity: 1.0,
            range: 3.0,
        };
        let light = ScriptLight::from_light_2d(&lamp);

        assert_eq!(light.to_light_2d().unwrap(), lamp);
        assert!(
            ScriptLight {
                kind: DIRECTIONAL,
                ..light
            }
            .to_light_2d()
            .is_err()
        );
    }

    #[test]
    fn fields_of_view_stay_showable() {
        let camera = |field_of_view| ScriptCamera3D {
            field_of_view,
            ..camera_3d(PERSPECTIVE_WORD)
        };

        assert!((camera(1.0).shown_field_of_view() - 1.0).abs() < f32::EPSILON);
        for broken in [0.0, -1.0, f32::NAN] {
            assert!(
                (camera(broken).shown_field_of_view() - MIN_FIELD_OF_VIEW).abs() < f32::EPSILON
            );
        }
        assert!((camera(10.0).shown_field_of_view() - MAX_FIELD_OF_VIEW).abs() < f32::EPSILON);
    }

    const PERSPECTIVE_WORD: &str = "perspective";

    fn camera_3d(projection: &str) -> ScriptCamera3D<'_> {
        ScriptCamera3D {
            id: 1,
            position: Vec3::ZERO,
            angles: Vec3::ZERO,
            projection,
            field_of_view: 1.0,
            size: 6.0,
            oblique_angle: 0.5,
            oblique_depth: 1.0,
        }
    }

    #[test]
    fn cameras_show_the_projection_their_word_names() {
        assert_eq!(
            camera_3d(PERSPECTIVE_WORD).shown_projection(),
            Projection::Perspective { vertical_fov: 1.0 }
        );
        assert_eq!(
            camera_3d("orthographic").shown_projection(),
            Projection::Parallel {
                view_height: 6.0,
                oblique_angle: 0.0,
                oblique_depth: 0.0
            }
        );
        assert_eq!(
            camera_3d("oblique").shown_projection(),
            Projection::Parallel {
                view_height: 6.0,
                oblique_angle: 0.5,
                oblique_depth: 1.0
            }
        );
        assert_eq!(
            camera_3d("fisheye").shown_projection(),
            camera_3d(PERSPECTIVE_WORD).shown_projection()
        );
    }

    #[test]
    fn parallel_sizes_stay_showable() {
        let broken = ScriptCamera3D {
            size: f32::NAN,
            oblique_angle: f32::INFINITY,
            oblique_depth: -2.0,
            ..camera_3d("oblique")
        };

        assert_eq!(
            broken.shown_projection(),
            Projection::Parallel {
                view_height: MIN_VIEW_SIZE,
                oblique_angle: 0.0,
                oblique_depth: 0.0
            }
        );
    }
}
