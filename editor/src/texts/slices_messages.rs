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
