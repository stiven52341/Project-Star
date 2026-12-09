//! The rows of an image's inspector that say how its textures on 3D
//! meshes are made (decision 96): what they show beyond their edges,
//! mipmaps, anisotropic filtering, the largest side and compression for
//! the GPU. Sprites keep
//! their textures as they are, so these rows only matter on meshes.

use eframe::egui;
use star_engine::star_assets::CompressionQuality;
use star_engine::star_render::TextureWrap;
use star_engine::star_scene::{ANISOTROPY_CHOICES, MAX_SIZE_CHOICES, TextureImport};

use crate::texts;

/// The ways a texture shows beyond its edges, to choose one.
const WRAPS: [TextureWrap; 3] = [TextureWrap::Repeat, TextureWrap::Clamp, TextureWrap::Mirror];

/// Whether and how hard a texture is compressed, to choose one.
const COMPRESSIONS: [Option<CompressionQuality>; 4] = [
    None,
    Some(CompressionQuality::Fast),
    Some(CompressionQuality::Normal),
    Some(CompressionQuality::High),
];

/// The rows of `import`, in a grid of two columns. Returns whether one
/// changed.
pub(super) fn texture_import_rows(ui: &mut egui::Ui, import: &mut TextureImport) -> bool {
    let texts = texts::current();
    let before = *import;
    ui.label(texts.texture_wrap())
        .on_hover_text(texts.texture_wrap_hint());
    egui::ComboBox::from_id_salt("texture_import_wrap")
        .selected_text(texts.texture_wrap_name(import.wrap))
        .show_ui(ui, |ui| {
            for wrap in WRAPS {
                ui.selectable_value(&mut import.wrap, wrap, texts.texture_wrap_name(wrap));
            }
        });
    ui.end_row();
    ui.label(texts.mipmaps())
        .on_hover_text(texts.mipmaps_hint());
    ui.checkbox(&mut import.mipmaps, "");
    ui.end_row();
    ui.label(texts.anisotropy())
        .on_hover_text(texts.anisotropy_hint());
    egui::ComboBox::from_id_salt("texture_import_anisotropy")
        .selected_text(texts.anisotropy_name(import.anisotropy))
        .show_ui(ui, |ui| {
            for samples in ANISOTROPY_CHOICES {
                ui.selectable_value(
                    &mut import.anisotropy,
                    samples,
                    texts.anisotropy_name(samples),
                );
            }
        });
    ui.end_row();
    ui.label(texts.max_size())
        .on_hover_text(texts.max_size_hint());
    egui::ComboBox::from_id_salt("texture_import_max_size")
        .selected_text(texts.max_size_name(import.max_size))
        .show_ui(ui, |ui| {
            let choices = std::iter::once(None).chain(MAX_SIZE_CHOICES.map(Some));
            for size in choices {
                ui.selectable_value(&mut import.max_size, size, texts.max_size_name(size));
            }
        });
    ui.end_row();
    compression_row(ui, import);
    *import != before
}

/// The row choosing whether and how hard `import` is compressed.
fn compression_row(ui: &mut egui::Ui, import: &mut TextureImport) {
    let texts = texts::current();
    ui.label(texts.compression())
        .on_hover_text(texts.compression_hint());
    egui::ComboBox::from_id_salt("texture_import_compression")
        .selected_text(texts.compression_name(import.compression))
        .show_ui(ui, |ui| {
            for compression in COMPRESSIONS {
                ui.selectable_value(
                    &mut import.compression,
                    compression,
                    texts.compression_name(compression),
                );
            }
        });
    ui.end_row();
}
