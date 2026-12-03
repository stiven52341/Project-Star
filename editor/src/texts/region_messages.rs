//! Texts of the window that edits a sprite's region, in each language.

use super::{Language, Texts};

impl Texts {
    pub(crate) const fn edit_region(&self) -> &'static str {
        self.pick("Edit region…", "Editar región…")
    }

    pub(crate) const fn edit_region_hint(&self) -> &'static str {
        self.pick(
            "Choose the part of the image shown by dragging a rectangle on it.",
            "Elige la parte de la imagen que se muestra arrastrando un rectángulo sobre ella.",
        )
    }

    pub(crate) const fn region_window_hint(&self) -> &'static str {
        self.pick(
            "Drag on the image to choose the part shown, or click one of its slices for the sprite to follow it. The wheel or a pinch zooms; drag with the middle or right button to move the image.",
            "Arrastra sobre la imagen para elegir la parte que se muestra, o haz clic en uno de sus cortes para que el sprite lo siga. La rueda o pellizcar acerca; arrastra con el botón central o el derecho para mover la imagen.",
        )
    }

    pub(crate) const fn snap_to(&self) -> &'static str {
        self.pick("Snap to", "Ajustar a")
    }

    pub(crate) const fn snap_pixels(&self) -> &'static str {
        self.pick("Pixels", "Píxeles")
    }

    pub(crate) const fn snap_cells(&self) -> &'static str {
        self.pick("Cells", "Celdas")
    }

    pub(crate) const fn cell_size(&self) -> &'static str {
        self.pick("Cell size", "Tamaño de celda")
    }

    pub(crate) const fn whole_image(&self) -> &'static str {
        self.pick("Whole image", "Imagen entera")
    }

    pub(crate) const fn done(&self) -> &'static str {
        self.pick("Done", "Listo")
    }

    pub(crate) const fn slice(&self) -> &'static str {
        self.pick("Slice", "Corte")
    }

    pub(crate) const fn no_slice(&self) -> &'static str {
        self.pick("None", "Ninguno")
    }

    pub(crate) const fn slice_hint(&self) -> &'static str {
        self.pick(
            "A slice of the image, by name: the sprite shows its rectangle instead of the region, and follows it when the image is cut again. Slices are kept in the image's settings.",
            "Un corte de la imagen, por su nombre: el sprite muestra su rectángulo en vez de la región, y lo sigue cuando la imagen se vuelve a cortar. Los cortes se guardan en los ajustes de la imagen.",
        )
    }

    pub(crate) const fn apply_image_settings(&self) -> &'static str {
        self.pick("Apply image settings", "Aplicar ajustes de la imagen")
    }

    pub(crate) const fn apply_image_settings_hint(&self) -> &'static str {
        self.pick(
            "Gives the sprite the filter, anchor and size (from its pixels per unit) of its image's settings again.",
            "Vuelve a dar al sprite el filtro, el ancla y el tamaño (por sus píxeles por unidad) de los ajustes de su imagen.",
        )
    }

    pub(crate) const fn image_not_loaded(&self) -> &'static str {
        self.pick(
            "The image cannot be loaded: see the console.",
            "No se puede cargar la imagen: mira la consola.",
        )
    }

    pub(crate) fn region_window_title(&self, image: &str) -> String {
        match self.language {
            Language::English => format!("Region of {image}"),
            Language::Spanish => format!("Región de {image}"),
        }
    }

    pub(crate) fn pixel_under_pointer(&self, x: u32, y: u32) -> String {
        match self.language {
            Language::English => format!("Pixel {x}, {y}"),
            Language::Spanish => format!("Píxel {x}, {y}"),
        }
    }
}
