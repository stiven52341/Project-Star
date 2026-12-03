//! Texts of the slices tab of an image, in each language.

use super::{Language, Texts};

impl Texts {
    pub(crate) const fn edit_slices(&self) -> &'static str {
        self.pick("Edit slices…", "Editar cortes…")
    }

    pub(crate) const fn edit_slices_hint(&self) -> &'static str {
        self.pick(
            "Cut the image into named rectangles, which sprites name and follow. Double-clicking the image opens them too.",
            "Corta la imagen en rectángulos con nombre, que los sprites nombran y siguen. Hacer doble clic en la imagen también los abre.",
        )
    }

    pub(crate) const fn slices_hint(&self) -> &'static str {
        self.pick(
            "Drag on the image to cut a slice; click one to select it, drag it to move it and drag its handles to resize it. The wheel or a pinch zooms; drag with the middle or right button to move the image. Delete removes the slice selected.",
            "Arrastra sobre la imagen para cortar un trozo; haz clic en uno para seleccionarlo, arrástralo para moverlo y arrastra sus asas para cambiar su tamaño. La rueda o pellizcar acerca; arrastra con el botón central o el derecho para mover la imagen. Supr borra el corte seleccionado.",
        )
    }

    pub(crate) const fn slices(&self) -> &'static str {
        self.pick("Slices", "Cortes")
    }

    pub(crate) const fn no_slices_hint(&self) -> &'static str {
        self.pick(
            "No slices yet: drag on the image to cut one.",
            "Aún no hay cortes: arrastra sobre la imagen para cortar uno.",
        )
    }

    pub(crate) const fn slice_name(&self) -> &'static str {
        self.pick("Name", "Nombre")
    }

    pub(crate) const fn slice_name_hint(&self) -> &'static str {
        self.pick(
            "Sprites name the slice by this name: renamed, those that used the old one no longer find it.",
            "Los sprites nombran el corte por este nombre: si se renombra, los que usaban el anterior ya no lo encuentran.",
        )
    }

    pub(crate) const fn slice_position(&self) -> &'static str {
        self.pick("Position (px)", "Posición (px)")
    }

    pub(crate) const fn slice_size(&self) -> &'static str {
        self.pick("Size (px)", "Tamaño (px)")
    }

    pub(crate) const fn delete_slice(&self) -> &'static str {
        self.pick("Delete slice", "Borrar corte")
    }

    pub(crate) const fn unnamed_slice(&self) -> &'static str {
        self.pick("(no name)", "(sin nombre)")
    }

    pub(crate) const fn grid_button(&self) -> &'static str {
        self.pick("Grid…", "Rejilla…")
    }

    pub(crate) const fn grid_button_hint(&self) -> &'static str {
        self.pick(
            "Cut the whole image into equal cells, as sprite sheets are drawn.",
            "Corta la imagen entera en celdas iguales, como se dibujan las hojas de sprites.",
        )
    }

    pub(crate) const fn automatic_button(&self) -> &'static str {
        self.pick("Automatic…", "Automático…")
    }

    pub(crate) const fn automatic_button_hint(&self) -> &'static str {
        self.pick(
            "Cut a slice around each part of the image that is seen, with transparent pixels between them.",
            "Corta un trozo alrededor de cada parte de la imagen que se ve, con píxeles transparentes entre ellas.",
        )
    }

    pub(crate) const fn cut_by_grid(&self) -> &'static str {
        self.pick("Cut by a grid", "Cortar por rejilla")
    }

    pub(crate) const fn cut_automatically(&self) -> &'static str {
        self.pick("Cut automatically", "Cortar automáticamente")
    }

    pub(crate) const fn cut_grid_by(&self) -> &'static str {
        self.pick("Cells by", "Celdas por")
    }

    pub(crate) const fn columns_and_rows(&self) -> &'static str {
        self.pick("Columns and rows", "Columnas y filas")
    }

    pub(crate) const fn grid_margin(&self) -> &'static str {
        self.pick("Margin (px)", "Margen (px)")
    }

    pub(crate) const fn grid_spacing(&self) -> &'static str {
        self.pick("Spacing (px)", "Separación (px)")
    }

    pub(crate) const fn skip_empty_cells(&self) -> &'static str {
        self.pick("Skip empty cells", "Saltar celdas vacías")
    }

    pub(crate) const fn skip_empty_cells_hint(&self) -> &'static str {
        self.pick(
            "Cells without a pixel seen get no slice.",
            "Las celdas sin ningún píxel visible no reciben corte.",
        )
    }

    pub(crate) const fn smallest_part(&self) -> &'static str {
        self.pick("Smallest size (px)", "Tamaño mínimo (px)")
    }

    pub(crate) const fn smallest_part_hint(&self) -> &'static str {
        self.pick(
            "Parts narrower or shorter than this get no slice, so loose specks are left out.",
            "Las partes más estrechas o más bajas que esto no reciben corte, así se dejan fuera las motas sueltas.",
        )
    }

    pub(crate) const fn names_prefix(&self) -> &'static str {
        self.pick("Names", "Nombres")
    }

    pub(crate) const fn names_prefix_hint(&self) -> &'static str {
        self.pick(
            "The new slices are called this and a number: coin_0, coin_1…",
            "Los cortes nuevos se llaman así y un número: coin_0, coin_1…",
        )
    }

    pub(crate) const fn keep_current_slices(&self) -> &'static str {
        self.pick("Keep the current slices", "Conservar los cortes actuales")
    }

    pub(crate) const fn keep_current_slices_hint(&self) -> &'static str {
        self.pick(
            "Off, the new slices replace those the image has. Nothing is written until the tab is saved.",
            "Desactivado, los cortes nuevos sustituyen a los que tiene la imagen. No se escribe nada hasta guardar la pestaña.",
        )
    }

    pub(crate) const fn apply(&self) -> &'static str {
        self.pick("Apply", "Aplicar")
    }

    pub(crate) fn slices_made(&self, count: usize) -> String {
        match (self.language, count) {
            (Language::English, 1) => "1 slice".to_owned(),
            (Language::English, _) => format!("{count} slices"),
            (Language::Spanish, 1) => "1 corte".to_owned(),
            (Language::Spanish, _) => format!("{count} cortes"),
        }
    }

    /// The title of the tab of the slices of the image called `image`.
    pub(crate) fn slices_tab_title(&self, image: &str) -> String {
        match self.language {
            Language::English => format!("Slices of {image}"),
            Language::Spanish => format!("Cortes de {image}"),
        }
    }

    pub(crate) fn slices_unreadable(&self, error: &str) -> String {
        match self.language {
            Language::English => format!("The slices cannot be read: {error}"),
            Language::Spanish => format!("No se pueden leer los cortes: {error}"),
        }
    }

    pub(crate) fn slices_not_saved(&self, error: &str) -> String {
        match self.language {
            Language::English => format!("The slices were not saved: {error}"),
            Language::Spanish => format!("Los cortes no se guardaron: {error}"),
        }
    }
}
