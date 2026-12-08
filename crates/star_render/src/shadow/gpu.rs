//! The shadows of a frame as `surface.wgsl` reads them, after its lights.

use star_math::Mat4;

use super::{CUBE_FACES, FrameShadows, MAX_POINT_SHADOWS, MAX_SPOT_SHADOWS};
use crate::bytes::extend_with_f32s;

/// Size of the shadows' part of the `Lights` struct of `surface.wgsl`: the
/// sun's view and texel sizes, the spots' views, the width of a texel of
/// their maps and how each spreads with distance, and the same for the
/// faces of the point lights' cubes.
pub(crate) const SHADOWS_SIZE: usize = MATRIX_SIZE
    + VECTOR_SIZE
    + MAX_SPOT_SHADOWS * MATRIX_SIZE
    + 2 * VECTOR_SIZE
    + MAX_POINT_SHADOWS * CUBE_FACES * MATRIX_SIZE
    + VECTOR_SIZE;
const MATRIX_SIZE: usize = 64;
const VECTOR_SIZE: usize = 16;

// The spreads of the spots fill one `vec4<f32>`, and those of the point
// lights another, after the width of their texels.
const _: () = assert!(MAX_SPOT_SHADOWS == 4 && MAX_POINT_SHADOWS == 2);

/// Writes `shadows`: where each map is, as seen from its light, and how
/// wide its texels are: across the map (from 0 to 1) and in the world.
pub(crate) fn encode_shadows(bytes: &mut Vec<u8>, shadows: &FrameShadows) {
    let start = bytes.len();
    let sun = shadows.sun.as_ref();
    let matrix = |bytes: &mut Vec<u8>, view: Option<Mat4>| {
        let view = view.unwrap_or(Mat4::IDENTITY);
        extend_with_f32s(bytes, view.to_columns().as_flattened());
    };
    matrix(bytes, sun.map(|sun| sun.view_projection));
    let sun_texel = sun.map_or([0.0; 2], |sun| [across(sun.texels), sun.texel_size]);
    extend_with_f32s(bytes, &[sun_texel[0], sun_texel[1], 0.0, 0.0]);
    for spot in &shadows.spots {
        matrix(bytes, spot.map(|spot| spot.view_projection));
    }
    extend_with_f32s(bytes, &[across(shadows.spot_texels), 0.0, 0.0, 0.0]);
    let spreads = shadows
        .spots
        .map(|spot| spot.map_or(0.0, |spot| spot.spread));
    extend_with_f32s(bytes, &spreads);
    for point in &shadows.points {
        for face in 0..CUBE_FACES {
            matrix(bytes, point.map(|point| point.faces[face]));
        }
    }
    let [first, second] = shadows
        .points
        .map(|point| point.map_or(0.0, |point| point.spread));
    extend_with_f32s(bytes, &[across(shadows.point_texels), first, second, 0.0]);
    debug_assert_eq!(bytes.len() - start, SHADOWS_SIZE);
}

/// How wide one texel of a map `texels` wide is, across it; 0 for no map.
fn across(texels: u32) -> f32 {
    // Texel counts are far below where `f32` skips whole numbers.
    #[allow(clippy::cast_precision_loss)]
    let texels = texels as f32;
    if texels > 0.0 { 1.0 / texels } else { 0.0 }
}
