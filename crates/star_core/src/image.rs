//! Pictures in memory: what image files decode to and textures are made from.

use crate::{EngineError, EngineResult};

mod mipmaps;

/// Bytes of one pixel: red, green, blue and alpha.
const BYTES_PER_PIXEL: u32 = 4;

/// One pixel: red, green, blue and alpha, from 0 to 255, in sRGB space.
pub type Rgba8 = [u8; 4];

/// A picture in memory: rows of pixels from the top-left corner, each pixel
/// 4 bytes (red, green, blue, alpha) in sRGB space, as image files store them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Image {
    /// Creates an image of `width` x `height` pixels from their bytes.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the image is empty or `pixels`
    /// does not hold exactly 4 bytes per pixel.
    pub fn from_rgba8(width: u32, height: u32, pixels: Vec<u8>) -> EngineResult<Self> {
        if width == 0 || height == 0 {
            return Err(EngineError::Asset(format!(
                "images need at least one pixel, got {width}x{height}"
            )));
        }
        if Some(pixels.len()) != byte_count(width, height) {
            return Err(EngineError::Asset(format!(
                "a {width}x{height} image needs {BYTES_PER_PIXEL} bytes per pixel, got {} bytes",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Width in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The bytes of every pixel, row by row from the top-left corner.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The pixel `x` pixels from the left side and `y` from the top;
    /// `None` outside the image.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<Rgba8> {
        let start = self.offset(x, y)?;
        let bytes = self.pixels.get(start..start + PIXEL_BYTES)?;
        bytes.try_into().ok()
    }

    /// Paints the pixel `x` pixels from the left side and `y` from the top
    /// with `color`, replacing it (alpha included: nothing is blended).
    /// Returns whether it is in the image; outside, nothing changes, so a
    /// brush may reach past the edges.
    pub fn set_pixel(&mut self, x: u32, y: u32, color: Rgba8) -> bool {
        let Some(start) = self.offset(x, y) else {
            return false;
        };
        match self.pixels.get_mut(start..start + PIXEL_BYTES) {
            Some(bytes) => {
                bytes.copy_from_slice(&color);
                true
            }
            None => false,
        }
    }

    /// Where the bytes of the pixel at `x`, `y` start; `None` outside the
    /// image.
    fn offset(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let row = usize::try_from(y)
            .ok()?
            .checked_mul(usize::try_from(self.width).ok()?)?;
        let index = row.checked_add(usize::try_from(x).ok()?)?;
        index.checked_mul(PIXEL_BYTES)
    }
}

/// [`BYTES_PER_PIXEL`] as an index into the bytes.
const PIXEL_BYTES: usize = BYTES_PER_PIXEL as usize;

/// Bytes needed by `width` x `height` pixels, if they fit in memory.
fn byte_count(width: u32, height: u32) -> Option<usize> {
    let pixels = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?;
    pixels.checked_mul(usize::try_from(BYTES_PER_PIXEL).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_keep_their_size_and_pixels() {
        let pixels = vec![255; 2 * 3 * 4];

        let image = Image::from_rgba8(2, 3, pixels.clone()).unwrap();

        assert_eq!((image.width(), image.height()), (2, 3));
        assert_eq!(image.pixels(), pixels);
    }

    #[test]
    fn empty_images_are_rejected() {
        assert!(Image::from_rgba8(0, 4, Vec::new()).is_err());
    }

    #[test]
    fn pixels_must_match_the_size() {
        assert!(Image::from_rgba8(2, 2, vec![0; 15]).is_err());
        assert!(Image::from_rgba8(2, 2, vec![0; 17]).is_err());
    }

    /// A 2 x 2 image: red, green on the top row; blue, clear below.
    fn four_colors() -> Image {
        let pixels = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [0; 4]];
        Image::from_rgba8(2, 2, pixels.concat()).unwrap()
    }

    #[test]
    fn pixels_are_read_row_by_row_from_the_top_left() {
        let image = four_colors();

        assert_eq!(image.pixel(0, 0), Some([255, 0, 0, 255]));
        assert_eq!(image.pixel(1, 0), Some([0, 255, 0, 255]));
        assert_eq!(image.pixel(0, 1), Some([0, 0, 255, 255]));
        assert_eq!(image.pixel(1, 1), Some([0; 4]));
        assert_eq!(image.pixel(2, 0), None);
        assert_eq!(image.pixel(0, 2), None);
    }

    #[test]
    fn painted_pixels_replace_the_color_and_its_alpha() {
        let mut image = four_colors();

        assert!(image.set_pixel(1, 1, [10, 20, 30, 40]));
        assert!(image.set_pixel(0, 0, [0; 4]));

        assert_eq!(image.pixel(1, 1), Some([10, 20, 30, 40]));
        assert_eq!(image.pixel(0, 0), Some([0; 4]));
        assert_eq!(&image.pixels()[12..], [10, 20, 30, 40]);
    }

    #[test]
    fn painting_outside_the_image_changes_nothing() {
        let mut image = four_colors();

        assert!(!image.set_pixel(2, 0, [9; 4]));
        assert!(!image.set_pixel(0, u32::MAX, [9; 4]));

        assert_eq!(image, four_colors());
    }

    #[test]
    fn sizes_too_big_for_memory_are_rejected() {
        assert_eq!(byte_count(u32::MAX, u32::MAX), None);
    }
}
