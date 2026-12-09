//! Texts of an image's settings in the inspector, in each language.

use star_engine::star_assets::CompressionQuality;
use star_engine::star_render::TextureWrap;

use super::{Language, Texts};

impl Texts {
    /// The title of the image's settings for 3D meshes.
    pub(crate) const fn on_3d_meshes(&self) -> &'static str {
        self.pick("On 3D meshes", "En mallas 3D")
    }

    pub(crate) const fn on_3d_meshes_hint(&self) -> &'static str {
        self.pick(
            "How meshes that show this image make its texture. Sprites take it as it is.",
            "Cómo crean su textura las mallas que muestran esta imagen. Los sprites la usan tal cual.",
        )
    }

    pub(crate) const fn texture_wrap(&self) -> &'static str {
        self.pick("Wrap", "Bordes")
    }

    pub(crate) const fn texture_wrap_hint(&self) -> &'static str {
        self.pick(
            "What the mesh shows beyond the image's edges, when its tiling or offset take it there",
            "Lo que muestra la malla más allá de los bordes de la imagen, cuando su repetición o su desplazamiento la llevan ahí",
        )
    }

    pub(crate) const fn texture_wrap_name(&self, wrap: TextureWrap) -> &'static str {
        match wrap {
            TextureWrap::Repeat => self.pick("Repeat", "Repetir"),
            TextureWrap::Clamp => {
                self.pick("Clamp (stretch the edges)", "Fijar (estirar los bordes)")
            }
            TextureWrap::Mirror => self.pick("Mirror", "Espejo"),
        }
    }

    pub(crate) const fn mipmaps(&self) -> &'static str {
        self.pick("Mipmaps", "Mipmaps")
    }

    pub(crate) const fn mipmaps_hint(&self) -> &'static str {
        self.pick(
            "Smaller copies of the image for when it is seen far away, so it does not shimmer; they take a third more memory",
            "Copias más pequeñas de la imagen para cuando se ve de lejos, así no parpadea; ocupan un tercio más de memoria",
        )
    }

    pub(crate) const fn anisotropy(&self) -> &'static str {
        self.pick("Anisotropic filtering", "Filtrado anisotrópico")
    }

    pub(crate) const fn anisotropy_hint(&self) -> &'static str {
        self.pick(
            "Keeps the image sharp on floors and walls seen at a slant; more costs more. Pixelated images ignore it",
            "Mantiene nítida la imagen en suelos y paredes vistos de lado; más cuesta más. Las imágenes pixeladas lo ignoran",
        )
    }

    pub(crate) fn anisotropy_name(&self, samples: u8) -> String {
        if samples <= 1 {
            self.pick("Off", "Desactivado").to_owned()
        } else {
            format!("{samples}×")
        }
    }

    pub(crate) const fn max_size(&self) -> &'static str {
        self.pick("Max size", "Tamaño máximo")
    }

    pub(crate) const fn max_size_hint(&self) -> &'static str {
        self.pick(
            "Bigger images are halved until their longest side fits, to save memory; the file keeps every pixel",
            "Las imágenes más grandes se reducen a la mitad hasta que su lado más largo cabe, para ahorrar memoria; el archivo conserva todos sus píxeles",
        )
    }

    pub(crate) fn max_size_name(&self, size: Option<u32>) -> String {
        size.map_or_else(
            || self.pick("No limit", "Sin límite").to_owned(),
            |pixels| format!("{pixels} px"),
        )
    }

    pub(crate) const fn compression(&self) -> &'static str {
        self.pick("Compression", "Compresión")
    }

    pub(crate) const fn compression_hint(&self) -> &'static str {
        self.pick(
            "Compresses the texture for the GPU ahead of time, so it takes about a quarter of the memory and loads faster. Higher qualities look closer to the image but take longer to make",
            "Comprime la textura para la GPU por adelantado, así ocupa alrededor de una cuarta parte de la memoria y carga más rápido. Las calidades más altas se parecen más a la imagen, pero tardan más en hacerse",
        )
    }

    pub(crate) const fn compression_name(
        &self,
        compression: Option<CompressionQuality>,
    ) -> &'static str {
        match compression {
            None => self.pick("Off", "Desactivada"),
            Some(CompressionQuality::Fast) => self.pick("Fast", "Rápida"),
            Some(CompressionQuality::Normal) => self.pick("Normal", "Normal"),
            Some(CompressionQuality::High) => self.pick("High quality", "Alta calidad"),
        }
    }

    pub(crate) const fn compressing(&self) -> &'static str {
        self.pick("Compressing…", "Comprimiendo…")
    }

    pub(crate) const fn compressed(&self) -> &'static str {
        self.pick("Compressed for the GPU", "Comprimida para la GPU")
    }

    pub(crate) fn uneven_sides(&self, width: u32, height: u32) -> String {
        match self.language {
            Language::English => format!(
                "Not compressed: as a texture it is {width} × {height} pixels, and only sides that are multiples of 4 can be. Meshes show it uncompressed"
            ),
            Language::Spanish => format!(
                "Sin comprimir: como textura mide {width} × {height} píxeles, y solo se pueden comprimir lados que sean múltiplos de 4. Las mallas la muestran sin comprimir"
            ),
        }
    }

    pub(crate) fn compression_failed(&self, error: &str) -> String {
        match self.language {
            Language::English => format!("It could not be compressed: {error}"),
            Language::Spanish => format!("No se pudo comprimir: {error}"),
        }
    }

    pub(crate) const fn image_settings(&self) -> &'static str {
        self.pick("Image settings", "Ajustes de la imagen")
    }

    pub(crate) const fn image_settings_hint(&self) -> &'static str {
        self.pick(
            "How sprites of this image start: they take these settings when they are made or given the image, and keep their own afterwards. Saved beside the image.",
            "Cómo empiezan los sprites de esta imagen: toman estos ajustes cuando se crean o se les da la imagen, y después conservan los suyos. Se guardan junto a la imagen.",
        )
    }

    pub(crate) const fn size_from_pixels(&self) -> &'static str {
        self.pick("Size from pixels", "Tamaño por píxeles")
    }

    pub(crate) const fn size_from_pixels_hint(&self) -> &'static str {
        self.pick(
            "New sprites measure the part of the image they show divided by the pixels per unit. Off, they keep the size they are made with.",
            "Los sprites nuevos miden la parte de la imagen que muestran dividida entre los píxeles por unidad. Desactivado, conservan el tamaño con el que se crean.",
        )
    }

    pub(crate) const fn pixels_per_unit(&self) -> &'static str {
        self.pick("Pixels per unit", "Píxeles por unidad")
    }

    pub(crate) fn whole_image_units(&self, width: f32, height: f32) -> String {
        match self.language {
            Language::English => format!("The whole image: {width} × {height} units"),
            Language::Spanish => format!("La imagen entera: {width} × {height} unidades"),
        }
    }

    pub(crate) fn image_settings_unsaved(&self, error: &str) -> String {
        match self.language {
            Language::English => format!("The settings could not be saved: {error}"),
            Language::Spanish => format!("No se pudieron guardar los ajustes: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_choices_are_named_in_the_language_shown() {
        let spanish = Language::Spanish.texts();

        assert_eq!(spanish.anisotropy_name(1), "Desactivado");
        assert_eq!(spanish.anisotropy_name(8), "8×");
        assert_eq!(spanish.max_size_name(None), "Sin límite");
        assert_eq!(spanish.max_size_name(Some(1024)), "1024 px");
        assert_eq!(spanish.texture_wrap_name(TextureWrap::Mirror), "Espejo");
        assert_eq!(spanish.compression_name(None), "Desactivada");
        assert!(spanish.uneven_sides(6, 8).contains("6 × 8"));
        assert_eq!(
            spanish.compression_name(Some(CompressionQuality::High)),
            "Alta calidad"
        );
    }
}
