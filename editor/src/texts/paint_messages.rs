//! Texts of an image's tab in the painting mode, in each language.

use super::{Language, Texts};

impl Texts {
    /// The mode of an image's tab that cuts it into slices.
    pub(crate) const fn slices_mode(&self) -> &'static str {
        self.pick("Slices", "Cortes")
    }

    /// The mode of an image's tab that paints its pixels.
    pub(crate) const fn paint_mode(&self) -> &'static str {
        self.pick("Paint", "Pintar")
    }

    /// The entry of the assets panel's “Create” menu that makes an image.
    pub(crate) const fn new_image(&self) -> &'static str {
        self.pick("Image…", "Imagen…")
    }

    pub(crate) const fn name_of_new_image(&self) -> &'static str {
        self.pick("New image:", "Imagen nueva:")
    }

    /// Before the width and height of a new image.
    pub(crate) const fn image_size(&self) -> &'static str {
        self.pick("Size (pixels)", "Tamaño (píxeles)")
    }

    pub(crate) const fn paint_hint(&self) -> &'static str {
        self.pick(
            "Hold the left button to paint; the wheel zooms and the right button moves the image. Save writes the image.",
            "Mantén el botón izquierdo para pintar; la rueda acerca y el botón derecho mueve la imagen. Guardar escribe la imagen.",
        )
    }

    pub(crate) const fn pencil(&self) -> &'static str {
        self.pick("Pencil", "Lápiz")
    }

    pub(crate) const fn eraser(&self) -> &'static str {
        self.pick("Eraser", "Borrador")
    }

    pub(crate) const fn fill(&self) -> &'static str {
        self.pick("Fill", "Relleno")
    }

    pub(crate) const fn picker(&self) -> &'static str {
        self.pick("Picker", "Cuentagotas")
    }

    pub(crate) const fn picker_hint(&self) -> &'static str {
        self.pick(
            "Click a pixel to take its color. Alt+click takes it with any tool.",
            "Haz clic en un píxel para tomar su color. Alt+clic lo toma con cualquier herramienta.",
        )
    }

    pub(crate) const fn paint_color(&self) -> &'static str {
        self.pick("Color", "Color")
    }

    pub(crate) const fn brush_size(&self) -> &'static str {
        self.pick("Brush", "Pincel")
    }

    pub(crate) const fn only_png_painted(&self) -> &'static str {
        self.pick(
            "only PNG images are painted: JPEG would lose quality each time it is saved",
            "solo se pintan imágenes PNG: un JPEG perdería calidad cada vez que se guarda",
        )
    }

    pub(crate) fn cannot_paint(&self, reason: &str) -> String {
        match self.language {
            Language::English => format!("This image cannot be painted: {reason}"),
            Language::Spanish => format!("Esta imagen no se puede pintar: {reason}"),
        }
    }

    pub(crate) fn image_not_saved(&self, error: &str) -> String {
        match self.language {
            Language::English => format!("The image was not saved: {error}"),
            Language::Spanish => format!("La imagen no se guardó: {error}"),
        }
    }
}
