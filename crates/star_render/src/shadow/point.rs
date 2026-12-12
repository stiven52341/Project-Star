//! The shadows of point lights: each one drawn six times with perspective
//! from its lamp, one face of a cube around it each, into six layers of the
//! lamps' maps. Every layer has the size the sharpest of them asks for.
//!
//! The faces are layers of a plain texture rather than a cube texture,
//! since arrays of cube textures are missing on some GPUs, and so the 3D
//! draws read them as they read the spots'.

use star_math::{Mat4, Vec3};

use super::{NEAR_SHARE, ShadowSettings, casters, packed, up_for};
use crate::{Light, PointLight};

/// The most point lights that cast a shadow in one frame: the first ones
/// that ask for it; later ones light without a shadow. Each draws its
/// casters six times.
pub const MAX_POINT_SHADOWS: usize = 2;

/// The faces of the cube around a lamp.
pub(crate) const CUBE_FACES: usize = 6;

/// Where each face of the cube looks: along +x, -x, +y, -y, +z and -z,
/// in the order `surface.wgsl` picks them.
const FACE_DIRECTIONS: [Vec3; CUBE_FACES] = [
    Vec3::new(1.0, 0.0, 0.0),
    Vec3::new(-1.0, 0.0, 0.0),
    Vec3::new(0.0, 1.0, 0.0),
    Vec3::new(0.0, -1.0, 0.0),
    Vec3::new(0.0, 0.0, 1.0),
    Vec3::new(0.0, 0.0, -1.0),
];

/// How far each face sees beyond its square of the cube: the tangent of
/// half its field. A little more than a right angle, so the filtering at
/// its edges still reads inside its own face.
const FACE_REACH: f32 = 1.05;

/// A point light that casts a shadow in a frame, and how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PointShadow {
    /// The lamp's position among the frame's lights.
    pub(crate) light: usize,
    /// From the world to the layer of each face of its cube, in the order
    /// of [`FACE_DIRECTIONS`].
    pub(crate) faces: [Mat4; CUBE_FACES],
    /// How wide one texel of its maps is one world unit away from the
    /// lamp: texels grow with the distance.
    pub(crate) spread: f32,
}

/// The shadows of the first [`MAX_POINT_SHADOWS`] point lights of
/// `lights` that cast one with `settings` (and can shine), one after the
/// other, and how many texels wide their maps are: the most any of them
/// asks for, and at most `max_texels`.
#[must_use]
pub(crate) fn point_shadows(
    lights: &[Light],
    settings: &ShadowSettings,
    max_texels: u32,
) -> ([Option<PointShadow>; MAX_POINT_SHADOWS], u32) {
    let (casting, texels) = casters::<_, MAX_POINT_SHADOWS>(
        lights,
        |light| match *light {
            Light::Point(lamp) => Some((lamp, settings.shadow_of(light)?)),
            _ => None,
        },
        max_texels,
    );
    let fitted = casting.into_iter().flatten().filter_map(|(light, lamp)| {
        let (faces, spread) = fit_point(&lamp, texels)?;
        Some(PointShadow {
            light,
            faces,
            spread,
        })
    });
    (packed(fitted), texels)
}

/// The views from `lamp` along each face of its cube, on maps of
/// `texels`, and how wide one texel is one world unit away; `None` for a
/// lamp that cannot shine.
fn fit_point(lamp: &PointLight, texels: u32) -> Option<([Mat4; CUBE_FACES], f32)> {
    if !(lamp.range.is_finite() && lamp.range > 0.0) || texels == 0 {
        return None;
    }
    let field = 2.0 * FACE_REACH.atan();
    let projection = Mat4::perspective(field, 1.0, lamp.range * NEAR_SHARE, lamp.range);
    let mut faces = [Mat4::IDENTITY; CUBE_FACES];
    for (face, direction) in faces.iter_mut().zip(FACE_DIRECTIONS) {
        let view = Mat4::look_at(lamp.position, lamp.position + direction, up_for(direction))?;
        *face = projection * view;
    }
    // Texel counts are far below where `f32` skips whole numbers.
    #[allow(clippy::cast_precision_loss)]
    let spread = 2.0 * FACE_REACH / texels as f32;
    faces
        .iter()
        .flat_map(|face| face.to_columns().into_iter().flatten())
        .chain([spread])
        .all(f32::is_finite)
        .then_some((faces, spread))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, LightShadow, ShadowResolution};

    const PLENTY: u32 = 8192;
    const LAMP_PLACE: Vec3 = Vec3::new(1.0, 2.0, 3.0);

    fn lamp(shadow: Option<ShadowResolution>) -> PointLight {
        PointLight {
            position: LAMP_PLACE,
            color: Color::WHITE,
            intensity: 1.0,
            range: 10.0,
            shadow: shadow.map_or(LightShadow::NONE, LightShadow::of),
        }
    }

    fn lights(lamps: &[PointLight]) -> Vec<Light> {
        lamps.iter().map(|&lamp| lamp.into()).collect()
    }

    #[test]
    fn lamps_with_a_shadow_cast_one_in_order() {
        let mut broken = lamp(Some(ShadowResolution::High));
        broken.range = f32::NAN;
        let lights = lights(&[lamp(None), broken, lamp(Some(ShadowResolution::Low))]);

        let (shadows, texels) = point_shadows(&lights, &ShadowSettings::default(), PLENTY);

        let cast: Vec<usize> = shadows
            .iter()
            .flatten()
            .map(|shadow| shadow.light)
            .collect();
        assert_eq!(cast, [2]);
        assert_eq!(texels, 2048, "the sharpest asked for, even if it fails");
    }

    #[test]
    fn only_the_first_lamps_cast_shadows() {
        let lights = lights(&[lamp(Some(ShadowResolution::Low)); MAX_POINT_SHADOWS + 1]);

        let (shadows, _) = point_shadows(&lights, &ShadowSettings::default(), 256);

        assert!(shadows.iter().all(Option::is_some));
        assert_eq!(
            shadows[MAX_POINT_SHADOWS - 1].unwrap().light,
            MAX_POINT_SHADOWS - 1
        );
        let (_, texels) = point_shadows(&lights, &ShadowSettings::default(), 256);
        assert_eq!(texels, 256, "no bigger than the GPU allows");
    }

    #[test]
    fn each_face_sees_its_side_of_the_lamp() {
        let lights = lights(&[lamp(Some(ShadowResolution::Low))]);
        let (shadows, _) = point_shadows(&lights, &ShadowSettings::default(), PLENTY);
        let shadow = shadows[0].unwrap();

        for (face, direction) in FACE_DIRECTIONS.iter().enumerate() {
            let near = shadow.faces[face].transform_point(LAMP_PLACE + *direction * 2.0);
            let far = shadow.faces[face].transform_point(LAMP_PLACE + *direction * 5.0);
            let beside = shadow.faces[face].transform_point(LAMP_PLACE - *direction * 2.0);
            assert!(
                near.x.abs() < 1e-5 && near.y.abs() < 1e-5,
                "{face}: {near:?}"
            );
            assert!(0.0 < near.z && near.z < far.z && far.z < 1.0, "{face}");
            assert!(beside.z > 1.0 || beside.z < 0.0, "{face}: behind the face");
        }
        assert!((shadow.spread - 2.0 * FACE_REACH / 512.0).abs() < 1e-7);
    }

    #[test]
    fn faces_overlap_a_little_at_their_edges() {
        let lights = lights(&[lamp(Some(ShadowResolution::Low))]);
        let (shadows, _) = point_shadows(&lights, &ShadowSettings::default(), PLENTY);
        let shadow = shadows[0].unwrap();

        // Exactly between the +x and +y faces: inside both.
        let edge = LAMP_PLACE + Vec3::new(3.0, 3.0, 0.0);
        for face in [0, 2] {
            let on_map = shadow.faces[face].transform_point(edge);
            assert!(
                on_map.x.abs() < 1.0 && on_map.y.abs() < 1.0,
                "{face}: {on_map:?}"
            );
        }
    }
}
