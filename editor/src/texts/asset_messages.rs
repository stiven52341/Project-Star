//! Texts about the files of the assets folder, in each language.

use super::{Language, Texts};
use crate::blueprint_editor::BlueprintTemplate;
use crate::script_editor::ScriptTemplate;
use crate::workspace::{AssetFileError, NewAsset};

impl Texts {
    /// What the “Create” menu calls a kind of new file.
    pub(crate) const fn new_asset_name(&self, kind: NewAsset) -> &'static str {
        match kind {
            NewAsset::Folder => self.pick("Folder", "Carpeta"),
            NewAsset::Scene => self.pick("Scene", "Escena"),
            NewAsset::Blueprint => self.pick("Blueprint", "Blueprint"),
            NewAsset::Script => self.pick("StarScript script", "Script de StarScript"),
            NewAsset::Rust => self.pick("Rust script", "Script de Rust"),
            NewAsset::Keyframes => self.pick("Keyframe animations", "Animaciones de keyframes"),
            NewAsset::States => self.pick("State machine", "Máquina de estados"),
            NewAsset::Template(template) => template.name(),
            NewAsset::ScriptTemplate(template) => template.name(),
        }
    }

    /// What a ready-made blueprint does, for its entry in the menu.
    pub(crate) const fn template_hint(&self, template: BlueprintTemplate) -> &'static str {
        match template {
            BlueprintTemplate::Movement2D => self.pick(
                "Moves the node with the actions left, right, up and down (WASD, arrows or the left stick). Adds the actions the project lacks.",
                "Mueve el nodo con las acciones left, right, up y down (WASD, flechas o el stick izquierdo). Añade al proyecto las acciones que le falten.",
            ),
            BlueprintTemplate::Movement3D => self.pick(
                "Moves the node over the ground with the actions left, right, up (forward) and down (back). Adds the actions the project lacks.",
                "Mueve el nodo por el suelo con las acciones left, right, up (adelante) y down (atrás). Añade al proyecto las acciones que le falten.",
            ),
            BlueprintTemplate::Platformer2D => self.pick(
                "A character of a platform game: runs with left and right and jumps with jump from a floor. It makes its own body if the node has none; put its image in a Sprite under it. The script of the same name jumps better. Adds the actions the project lacks.",
                "Un personaje de juego de plataformas: corre con left y right y salta con jump desde el suelo. Se crea su propio cuerpo si el nodo no tiene; pon su imagen en un Sprite debajo. El script del mismo nombre salta mejor. Añade al proyecto las acciones que le falten.",
            ),
            BlueprintTemplate::TopDown2D => self.pick(
                "A character seen from above: walks in eight directions with left, right, up and down, sliding along walls, without gravity. It makes its own body if the node has none; put its image in a Sprite under it. Adds the actions the project lacks.",
                "Un personaje visto desde arriba: camina en ocho direcciones con left, right, up y down, deslizándose por las paredes y sin gravedad. Se crea su propio cuerpo si el nodo no tiene; pon su imagen en un Sprite debajo. Añade al proyecto las acciones que le falten.",
            ),
            BlueprintTemplate::Spinner2D => self.pick(
                "Turns the node all the time, speed radians a second.",
                "Gira el nodo sin parar, speed radianes por segundo.",
            ),
            BlueprintTemplate::Spinner3D => self.pick(
                "Turns the node around its vertical axis, speed radians a second.",
                "Gira el nodo sobre su eje vertical, speed radianes por segundo.",
            ),
            BlueprintTemplate::Mover2D => self.pick(
                "Moves the node in a straight line at velocity_x and velocity_y units a second: bullets, clouds.",
                "Mueve el nodo en línea recta a velocity_x y velocity_y unidades por segundo: balas, nubes.",
            ),
            BlueprintTemplate::Mover3D => self.pick(
                "Moves the node in a straight line at velocity_x, velocity_y and velocity_z units a second.",
                "Mueve el nodo en línea recta a velocity_x, velocity_y y velocity_z unidades por segundo.",
            ),
            BlueprintTemplate::Lifetime => self.pick(
                "Removes the node from the game after seconds seconds: bullets, effects.",
                "Quita el nodo del juego pasados seconds segundos: balas, efectos.",
            ),
        }
    }

    /// What a ready-made script does, for its entry in the menu.
    pub(crate) const fn script_template_hint(&self, template: ScriptTemplate) -> &'static str {
        match template {
            ScriptTemplate::Platformer2D => self.pick(
                "A character of a platform game: runs with left and right (A/D, arrows or the left stick) and jumps with jump (Space or the gamepad's lower button) from a floor, higher the longer it is held. It makes its own body if the node has none; put its image in a Sprite under it. Adds the actions the project lacks.",
                "Un personaje de juego de plataformas: corre con left y right (A/D, flechas o el stick izquierdo) y salta con jump (Espacio o el botón inferior del mando) desde el suelo, más alto cuanto más se mantiene. Se crea su propio cuerpo si el nodo no tiene; pon su imagen en un Sprite debajo. Añade al proyecto las acciones que le falten.",
            ),
            ScriptTemplate::TopDown2D => self.pick(
                "A character seen from above: walks in eight directions with left, right, up and down (WASD, arrows or the left stick), no faster diagonally, without gravity. It makes its own body if the node has none; put its image in a Sprite under it. Adds the actions the project lacks.",
                "Un personaje visto desde arriba: camina en ocho direcciones con left, right, up y down (WASD, flechas o el stick izquierdo), sin ir más rápido en diagonal y sin gravedad. Se crea su propio cuerpo si el nodo no tiene; pon su imagen en un Sprite debajo. Añade al proyecto las acciones que le falten.",
            ),
            ScriptTemplate::Character3D => self.pick(
                "A character of a 3D game: walks with left, right, up and down (WASD, arrows or the left stick) as the game's 3D camera sees them, and jumps with jump (Space or the gamepad's lower button) from a floor. It makes its own body if the node has none; put its model in a 3D node under it, which turns to face where it walks. If the game has no 3D camera it makes one that turns around it with the mouse, which the game captures, or with look_left, look_right, look_up and look_down (JKLI or the right stick), and pause (Escape or start) lets the mouse go. Adds the actions the project lacks.",
                "Un personaje de un juego 3D: camina con left, right, up y down (WASD, flechas o el stick izquierdo) según los ve la cámara 3D del juego, y salta con jump (Espacio o el botón inferior del mando) desde el suelo. Se crea su propio cuerpo si el nodo no tiene; pon su modelo en un nodo 3D debajo, que gira hacia donde camina. Si el juego no tiene cámara 3D crea una que gira a su alrededor con el ratón, que el juego captura, o con look_left, look_right, look_up y look_down (JKLI o el stick derecho), y pause (Escape o start) suelta el ratón. Añade al proyecto las acciones que le falten.",
            ),
            ScriptTemplate::FirstPerson3D => self.pick(
                "A character of a 3D game seen through its own eyes: looks around with the mouse, which the game captures, or with look_left, look_right, look_up and look_down (JKLI or the right stick), walks where it looks with left, right, up and down (WASD, arrows or the left stick), jumps with jump (Space or the gamepad's lower button) from a floor, and lets the mouse go with pause (Escape or start). It makes its own body and camera if the node has none. Adds the actions the project lacks.",
                "Un personaje de un juego 3D visto por sus propios ojos: mira alrededor con el ratón, que el juego captura, o con look_left, look_right, look_up y look_down (JKLI o el stick derecho), camina hacia donde mira con left, right, up y down (WASD, flechas o el stick izquierdo), salta con jump (Espacio o el botón inferior del mando) desde el suelo y suelta el ratón con pause (Escape o start). Se crea su propio cuerpo y su cámara si el nodo no los tiene. Añade al proyecto las acciones que le falten.",
            ),
        }
    }

    /// What “Create > Player” calls the player that `template` moves.
    pub(crate) const fn player_name(&self, template: ScriptTemplate) -> &'static str {
        match template {
            ScriptTemplate::Platformer2D => self.pick("Platformer", "De plataformas"),
            ScriptTemplate::TopDown2D => self.pick("Top-down", "Visto desde arriba"),
            ScriptTemplate::Character3D => self.pick("Third person", "En tercera persona"),
            ScriptTemplate::FirstPerson3D => self.pick("First person", "En primera persona"),
        }
    }

    /// What “Create > Player” makes for the player that `template` moves.
    pub(crate) fn player_hint(&self, template: ScriptTemplate) -> String {
        let name = template.name();
        match self.language {
            Language::English => format!(
                "A node ready to play, with its body, a stand-in for its look and a camera if the scene has no main one. The script {name} moves it: it is copied to the assets, with the actions it reads, if the project does not have it."
            ),
            Language::Spanish => format!(
                "Un nodo listo para jugar, con su cuerpo, un aspecto provisional y una cámara si la escena no tiene una principal. Lo mueve el script {name}: se copia a los recursos, con las acciones que lee, si el proyecto no lo tiene."
            ),
        }
    }

    /// The label of the field that names a new file of `kind`.
    pub(crate) const fn name_of_new(&self, kind: NewAsset) -> &'static str {
        match kind {
            NewAsset::Folder => self.pick("New folder:", "Carpeta nueva:"),
            NewAsset::Scene => self.pick("New scene:", "Escena nueva:"),
            NewAsset::Blueprint | NewAsset::Template(_) => {
                self.pick("New blueprint:", "Blueprint nuevo:")
            }
            NewAsset::Script | NewAsset::ScriptTemplate(_) => {
                self.pick("New StarScript script:", "Script de StarScript nuevo:")
            }
            NewAsset::Rust => self.pick("New Rust script:", "Script de Rust nuevo:"),
            NewAsset::Keyframes => self.pick(
                "New keyframe animations:",
                "Animaciones de keyframes nuevas:",
            ),
            NewAsset::States => self.pick("New state machine:", "Máquina de estados nueva:"),
        }
    }

    /// Asks before deleting the file or folder called `name`.
    pub(crate) fn delete_question(&self, name: &str, is_folder: bool) -> String {
        match (self.language, is_folder) {
            (Language::English, false) => format!("Delete {name}? This cannot be undone."),
            (Language::English, true) => {
                format!("Delete the folder {name} and everything in it? This cannot be undone.")
            }
            (Language::Spanish, false) => format!("¿Eliminar {name}? No se puede deshacer."),
            (Language::Spanish, true) => {
                format!("¿Eliminar la carpeta {name} y todo lo que contiene? No se puede deshacer.")
            }
        }
    }

    pub(crate) fn asset_file_error(&self, error: &AssetFileError) -> String {
        match (error, self.language) {
            (AssetFileError::InvalidName, _) => self
                .pick(
                    "Names may have letters, digits, spaces, - and _, and start with a letter, a digit or _.",
                    "Los nombres pueden tener letras, números, espacios, - y _, y empezar por una letra, un número o _.",
                )
                .to_owned(),
            (AssetFileError::InvalidCodeName, _) => self
                .pick(
                    "Code is named with letters, digits and _, starting with a letter or _.",
                    "El código se nombra con letras, números y _, empezando por una letra o _.",
                )
                .to_owned(),
            (AssetFileError::AlreadyExists(path), Language::English) => {
                format!("{path} already exists.")
            }
            (AssetFileError::AlreadyExists(path), Language::Spanish) => {
                format!("Ya existe {path}.")
            }
            (AssetFileError::ClassExists(class), Language::English) => format!(
                "The class {class} already exists, in the engine or in another script or blueprint: scripts and blueprints are one program, so each class needs its own name."
            ),
            (AssetFileError::ClassExists(class), Language::Spanish) => format!(
                "La clase {class} ya existe, en el motor o en otro script o blueprint: los scripts y blueprints forman un solo programa, así que cada clase necesita su propio nombre."
            ),
            (AssetFileError::Io(error), Language::English) => format!("The disk refused: {error}"),
            (AssetFileError::Io(error), Language::Spanish) => {
                format!("El disco lo rechazó: {error}")
            }
        }
    }
}
