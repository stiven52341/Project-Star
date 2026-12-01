//! Texts of an image's settings in the inspector, in each language.

use super::{Language, Texts};

impl Texts {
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
