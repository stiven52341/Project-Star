//! Smaller copies of an image, each half the size of the one before:
//! mipmaps, which the GPU reads when a texture is drawn smaller than its
//! pixels, so far surfaces do not shimmer. Pixels are averaged in linear
//! light, as the eye sums light, and weighted by how opaque they are, so
//! transparent pixels do not darken the edges around them.

use super::Image;

/// The bytes of one RGBA8 pixel.
const CHANNELS: usize = 4;
/// Where the alpha is among a pixel's bytes.
const ALPHA: usize = 3;
/// Byte values, as a number.
const BYTE_MAX: f32 = 255.0;
/// The sRGB curve: below this linear value it is a straight line.
const LINEAR_KNEE: f32 = 0.003_130_8;
const ENCODED_KNEE: f32 = 0.040_45;
const LINEAR_SLOPE: f32 = 12.92;
const CURVE_SCALE: f32 = 1.055;
const CURVE_OFFSET: f32 = 0.055;
const GAMMA: f32 = 2.4;

impl Image {
    /// Half as wide and high, at least one pixel each way: each pixel
    /// averages the two by two it covers (the last row or column of an
    /// odd side is shared).
    #[must_use]
    pub fn halved(&self) -> Self {
        let width = (self.width / 2).max(1);
        let height = (self.height / 2).max(1);
        let decode = decoding_table();
        let mut pixels = Vec::with_capacity(width as usize * height as usize * CHANNELS);
        for row in 0..height {
            for column in 0..width {
                let sources = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, down)| {
                    let x = (column * 2 + right).min(self.width - 1);
                    let y = (row * 2 + down).min(self.height - 1);
                    (y as usize * self.width as usize + x as usize) * CHANNELS
                });
                pixels.extend_from_slice(&self.average(&sources, &decode));
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Every smaller level after this one, down to one pixel: its
    /// mipmaps.
    #[must_use]
    pub fn mipmaps(&self) -> Vec<Self> {
        let mut levels: Vec<Self> = Vec::new();
        let mut last = self;
        while last.width > 1 || last.height > 1 {
            levels.push(last.halved());
            last = levels.last().unwrap_or(self);
        }
        levels
    }

    /// Halved until neither side is longer than `max_side` (itself, at
    /// least 1).
    #[must_use]
    pub fn shrunk_to(self, max_side: u32) -> Self {
        let mut level = self;
        while level.width.max(level.height) > max_side.max(1) {
            level = level.halved();
        }
        level
    }

    /// The levels a texture of this image is made of: the image halved
    /// until its longest side fits `max_size` (whole with `None`), then,
    /// with `mipmaps`, each smaller level down to one pixel. The renderer
    /// uploads them, and compressing for the GPU starts from them, so
    /// both make the same texture.
    #[must_use]
    pub fn texture_levels(self, max_size: Option<u32>, mipmaps: bool) -> Vec<Self> {
        let whole = match max_size {
            Some(longest) => self.shrunk_to(longest),
            None => self,
        };
        let smaller = if mipmaps { whole.mipmaps() } else { Vec::new() };
        let mut levels = Vec::with_capacity(smaller.len() + 1);
        levels.push(whole);
        levels.extend(smaller);
        levels
    }

    /// The average of the pixels starting at the bytes `sources`.
    fn average(&self, sources: &[usize; 4], decode: &[f32; 256]) -> [u8; CHANNELS] {
        let mut color = [0.0_f32; 3];
        let mut alpha = 0.0;
        for &start in sources {
            let weight = f32::from(self.pixels[start + ALPHA]) / BYTE_MAX;
            alpha += weight;
            for (channel, sum) in color.iter_mut().enumerate() {
                *sum += decode[usize::from(self.pixels[start + channel])] * weight;
            }
        }
        let pixels = 4.0;
        let [red, green, blue] = if alpha > 0.0 {
            color.map(|sum| encode(sum / alpha))
        } else {
            // All transparent: their colors, unweighted, for filtering.
            let mut plain = [0.0_f32; 3];
            for &start in sources {
                for (channel, sum) in plain.iter_mut().enumerate() {
                    *sum += decode[usize::from(self.pixels[start + channel])];
                }
            }
            plain.map(|sum| encode(sum / pixels))
        };
        [red, green, blue, to_byte(alpha / pixels)]
    }
}

/// Every byte value of the sRGB curve, as linear light from 0 to 1.
fn decoding_table() -> [f32; 256] {
    std::array::from_fn(|byte| {
        #[expect(clippy::cast_precision_loss, reason = "byte values are exact in f32")]
        let encoded = byte as f32 / BYTE_MAX;
        if encoded <= ENCODED_KNEE {
            encoded / LINEAR_SLOPE
        } else {
            ((encoded + CURVE_OFFSET) / CURVE_SCALE).powf(GAMMA)
        }
    })
}

/// Linear light from 0 to 1 as a byte of the sRGB curve.
fn encode(linear: f32) -> u8 {
    let linear = linear.clamp(0.0, 1.0);
    to_byte(if linear <= LINEAR_KNEE {
        linear * LINEAR_SLOPE
    } else {
        CURVE_SCALE * linear.powf(GAMMA.recip()) - CURVE_OFFSET
    })
}

/// A value from 0 to 1 as the nearest byte.
fn to_byte(value: f32) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped from 0 to 255 first"
    )]
    let byte = (value.clamp(0.0, 1.0) * BYTE_MAX).round() as u8;
    byte
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compressed_image::full_level_count;

    fn level(width: u32, height: u32, pixels: &[[u8; 4]]) -> Image {
        Image::from_rgba8(width, height, pixels.as_flattened().to_vec()).unwrap()
    }

    fn sizes(levels: &[Image]) -> Vec<(u32, u32)> {
        levels
            .iter()
            .map(|level| (level.width(), level.height()))
            .collect()
    }

    #[test]
    fn halving_averages_in_linear_light() {
        let checker = level(2, 2, &[[0, 0, 0, 255], [255; 4], [255; 4], [0, 0, 0, 255]]);

        let half = checker.halved();

        assert_eq!((half.width(), half.height()), (1, 1));
        // Half the light of white is 188 in sRGB, not 128.
        assert_eq!(half.pixels(), [188, 188, 188, 255]);
    }

    #[test]
    fn transparent_pixels_do_not_darken_the_rest() {
        let edge = level(2, 1, &[[255, 0, 0, 255], [0, 0, 0, 0]]);

        assert_eq!(edge.halved().pixels(), [255, 0, 0, 128]);
    }

    #[test]
    fn mipmaps_go_down_to_one_pixel() {
        let wide = level(4, 2, &[[10, 20, 30, 255]; 8]);

        assert_eq!(sizes(&wide.mipmaps()), [(2, 1), (1, 1)]);
        assert_eq!(full_level_count(4, 2), 3);
        assert!(
            wide.mipmaps()
                .iter()
                .all(|level| level.pixels() == [10, 20, 30, 255].repeat(level.pixels().len() / 4))
        );
    }

    #[test]
    fn big_images_shrink_to_the_largest_side_allowed() {
        let big = level(8, 4, &[[1, 2, 3, 255]; 32]);

        let shrunk = big.clone().shrunk_to(2);

        assert_eq!((shrunk.width(), shrunk.height()), (2, 1));
        assert_eq!(big.clone().shrunk_to(8), big);
    }

    #[test]
    fn textures_are_shrunk_first_then_get_their_mipmaps() {
        let big = level(8, 4, &[[1, 2, 3, 255]; 32]);

        assert_eq!(
            sizes(&big.clone().texture_levels(Some(4), true)),
            [(4, 2), (2, 1), (1, 1)]
        );
        assert_eq!(sizes(&big.clone().texture_levels(None, false)), [(8, 4)]);
    }
}
