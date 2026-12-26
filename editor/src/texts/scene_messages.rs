//! Texts about scenes and the values of their nodes, in each language.

use star_engine::prelude::{BodyKind, ShadowResolution, TextureFilter};
use star_engine::star_assets::BuiltinImage;
use star_engine::star_scene::CameraProjection;
use star_script::{AspectProfile, ScreenAdapt, ShowFps};

use super::{Language, Texts};
use crate::scene_editor::{CameraProfile, LightKind, Space, Tool};

impl Texts {
    pub(crate) const fn tool_name(&self, tool: Tool) -> &'static str {
        match tool {
            Tool::View => self.pick("View", "Ver"),
            Tool::Move => self.pick("Move", "Mover"),
            Tool::Rotate => self.pick("Rotate", "Rotar"),
            Tool::Scale => self.pick("Scale", "Escalar"),
        }
    }

    pub(crate) const fn tool_hint(&self, tool: Tool) -> &'static str {
        match tool {
            Tool::View => self.pick(
                "Dragging only moves the camera (Q)",
                "Arrastrar solo mueve la cámara (Q)",
            ),
            Tool::Move => self.pick(
                "Drag the arrows or the square to move the node selected (W)",
                "Arrastra las flechas o el cuadro para mover el nodo seleccionado (W)",
            ),
            Tool::Rotate => self.pick(
                "Drag a ring to turn the node selected (E)",
                "Arrastra un anillo para rotar el nodo seleccionado (E)",
            ),
            Tool::Scale => self.pick(
                "Drag a box to scale along an axis, or the square to scale evenly (R)",
                "Arrastra una caja para escalar en un eje, o el cuadro para escalar por igual (R)",
            ),
        }
    }

    /// The button that switches the space of the handles, named after the
    /// one they follow.
    pub(crate) const fn space_name(&self, space: Space) -> &'static str {
        match space {
            Space::World => self.pick("Global", "Global"),
            Space::Local => self.pick("Local", "Local"),
        }
    }

    pub(crate) const fn space_hint(&self) -> &'static str {
        self.pick(
            "Whether the arrows and rings follow the world's axes (Global) or the node's own (Local); scaling always follows its own (X)",
            "Si las flechas y los anillos siguen los ejes del mundo (Global) o los del propio nodo (Local); escalar siempre sigue los suyos (X)",
        )
    }

    /// The title of the section of the `export` fields of `class`.
    pub(crate) fn exported_section(&self, class: &str) -> String {
        match self.language {
            Language::English => format!("{class} (export fields)"),
            Language::Spanish => format!("{class} (campos export)"),
        }
    }

    pub(crate) fn scene_unreadable(&self, reason: &str) -> String {
        match self.language {
            Language::English => format!("Could not open the scene: {reason}"),
            Language::Spanish => format!("No se pudo abrir la escena: {reason}"),
        }
    }

    pub(crate) fn scene_not_saved(&self, reason: &str) -> String {
        match self.language {
            Language::English => format!("Could not save the scene: {reason}"),
            Language::Spanish => format!("No se pudo guardar la escena: {reason}"),
        }
    }

    /// The Project menu's entry of when the game shows its frames per
    /// second.
    pub(crate) const fn show_fps(&self) -> &'static str {
        self.pick("Show FPS", "Mostrar FPS")
    }

    pub(crate) const fn show_fps_choice(&self, choice: ShowFps) -> &'static str {
        match choice {
            ShowFps::Editor => self.pick("When played from the editor", "Al jugar desde el editor"),
            ShowFps::Always => {
                self.pick("Always, exported games too", "Siempre, también exportado")
            }
            ShowFps::Never => self.pick("Never (F3 shows them)", "Nunca (F3 los muestra)"),
        }
    }

    /// An image the engine brings, as image choices and “Create” name it.
    pub(crate) const fn builtin_image(&self, image: BuiltinImage) -> &'static str {
        match image {
            BuiltinImage::Square => self.pick("Square", "Cuadrado"),
            BuiltinImage::Circle => self.pick("Circle", "Círculo"),
        }
    }

    /// The body's shape row when it is the shape of its sprite.
    pub(crate) const fn shape_of_sprite(&self) -> &'static str {
        self.pick("From the sprite", "La del sprite")
    }

    /// The steepest slope a character stands on.
    pub(crate) const fn max_slope(&self) -> &'static str {
        self.pick("Steepest slope", "Pendiente máxima")
    }

    /// The highest step a character climbs.
    pub(crate) const fn step_height(&self) -> &'static str {
        self.pick("Step height", "Altura de escalón")
    }

    pub(crate) const fn body_kind_name(&self, kind: BodyKind) -> &'static str {
        match kind {
            BodyKind::Dynamic => self.pick("Dynamic", "Dinámico"),
            BodyKind::Static => self.pick("Static", "Estático"),
            BodyKind::Kinematic => self.pick("Kinematic", "Cinemático"),
            BodyKind::Character => self.pick("Character", "Personaje"),
        }
    }

    pub(crate) const fn filter_name(&self, filter: TextureFilter) -> &'static str {
        match filter {
            TextureFilter::Smooth => self.pick("Smooth", "Suave"),
            TextureFilter::Pixelated => self.pick("Pixelated", "Pixelado"),
        }
    }

    pub(crate) const fn shadows(&self) -> &'static str {
        self.pick("Shadows", "Sombras")
    }

    pub(crate) const fn shadows_hint(&self) -> &'static str {
        self.pick(
            "Whether the light casts shadows of the meshes in its way; Project does as Project > Shadows… says for its kind. In each frame only the first directional light, the first 4 spots and the first 2 point lights that cast them do",
            "Si la luz proyecta sombras de las mallas que encuentra; Proyecto hace lo que diga Proyecto > Sombras… para su tipo. En cada fotograma solo las proyectan la primera luz direccional, los 4 primeros focos y las 2 primeras luces puntuales que las tengan",
        )
    }

    /// The choice that follows the project's shadows.
    pub(crate) const fn project_choice(&self) -> &'static str {
        self.pick("Project", "Proyecto")
    }

    pub(crate) const fn on_off(&self, on: bool) -> &'static str {
        if on {
            self.pick("On", "Sí")
        } else {
            self.pick("Off", "No")
        }
    }

    pub(crate) const fn light_resolution_hint(&self) -> &'static str {
        self.pick(
            "How sharp the light's shadow is; Project uses the resolution of Project > Shadows…",
            "Qué tan nítida es la sombra de la luz; Proyecto usa la resolución de Proyecto > Sombras…",
        )
    }

    /// The Project menu's entry of the sharpest shadows of the game.
    pub(crate) const fn aspect(&self) -> &'static str {
        self.pick("Screen aspect", "Aspecto de pantalla")
    }

    pub(crate) const fn aspect_hint(&self) -> &'static str {
        self.pick(
            "The shape the game is made for: its window opens with it, and the cameras' views are drawn with it",
            "La forma para la que se hace el juego: su ventana se abre con ella, y las vistas de las cámaras se dibujan con ella",
        )
    }

    pub(crate) const fn projection(&self) -> &'static str {
        self.pick("Projection", "Proyección")
    }

    pub(crate) const fn projection_name(&self, projection: CameraProjection) -> &'static str {
        match projection {
            CameraProjection::Perspective => self.pick("Perspective", "Perspectiva"),
            CameraProjection::Orthographic => self.pick("Orthographic", "Ortográfica"),
            CameraProjection::Oblique => self.pick("Oblique", "Oblicua"),
        }
    }

    pub(crate) const fn view_size(&self) -> &'static str {
        self.pick("Size", "Tamaño")
    }

    pub(crate) const fn oblique_angle(&self) -> &'static str {
        self.pick("Depth angle", "Ángulo de la profundidad")
    }

    pub(crate) const fn oblique_depth(&self) -> &'static str {
        self.pick("Depth length", "Largo de la profundidad")
    }

    pub(crate) const fn camera_profile(&self) -> &'static str {
        self.pick("Profile", "Perfil")
    }

    pub(crate) const fn camera_profile_prompt(&self) -> &'static str {
        self.pick("Apply…", "Aplicar…")
    }

    pub(crate) const fn camera_profile_name(&self, profile: CameraProfile) -> &'static str {
        match profile {
            CameraProfile::Isometric => self.pick("Isometric", "Isométrica"),
            CameraProfile::Dimetric => self.pick("Dimetric 2:1", "Dimétrica 2:1"),
            CameraProfile::Trimetric => self.pick("Trimetric", "Trimétrica"),
            CameraProfile::Front => self.pick("Front", "Frontal"),
            CameraProfile::Cavalier => self.pick("Cavalier", "Caballera"),
            CameraProfile::Cabinet => self.pick("Cabinet", "Gabinete"),
            CameraProfile::Military => self.pick("Military", "Militar"),
        }
    }

    pub(crate) const fn camera_profile_hint(&self, profile: CameraProfile) -> &'static str {
        match profile {
            CameraProfile::Isometric => self.pick(
                "Orthographic, turned 45° and looking 35.26° down: the three axes look alike",
                "Ortográfica, girada 45° y mirando 35,26° hacia abajo: los tres ejes se ven iguales",
            ),
            CameraProfile::Dimetric => self.pick(
                "Orthographic, turned 45° and looking 30° down: the 2:1 view of pixel art",
                "Ortográfica, girada 45° y mirando 30° hacia abajo: la vista 2:1 del pixel art",
            ),
            CameraProfile::Trimetric => self.pick(
                "Orthographic, turned 30° and looking 30° down: each axis looks different",
                "Ortográfica, girada 30° y mirando 30° hacia abajo: cada eje se ve distinto",
            ),
            CameraProfile::Front => self.pick(
                "Orthographic, looking straight ahead: a front or side view",
                "Ortográfica, mirando de frente: una vista frontal o lateral",
            ),
            CameraProfile::Cavalier => self.pick(
                "Oblique, from the front, with depth drawn at 45° full length",
                "Oblicua, de frente, con la profundidad dibujada a 45° y a tamaño completo",
            ),
            CameraProfile::Cabinet => self.pick(
                "Oblique, from the front, with depth drawn at 45° half length: looks natural",
                "Oblicua, de frente, con la profundidad dibujada a 45° y a la mitad: se ve natural",
            ),
            CameraProfile::Military => self.pick(
                "Oblique, turned 45°: the floor in its true shape, with heights drawn upwards",
                "Oblicua, girada 45°: el suelo con su forma real y las alturas hacia arriba",
            ),
        }
    }

    pub(crate) const fn adapt(&self) -> &'static str {
        self.pick("Other screens", "Otras pantallas")
    }

    pub(crate) const fn adapt_name(&self, choice: ScreenAdapt) -> &'static str {
        match choice {
            ScreenAdapt::KeepHeight => self.pick("Keep the height", "Mantener el alto"),
            ScreenAdapt::KeepWidth => self.pick("Keep the width", "Mantener el ancho"),
            ScreenAdapt::Expand => self.pick("Expand", "Expandir"),
            ScreenAdapt::Bars => self.pick("Black bars", "Barras negras"),
        }
    }

    pub(crate) const fn adapt_hint(&self, choice: ScreenAdapt) -> &'static str {
        match choice {
            ScreenAdapt::KeepHeight => self.pick(
                "Screens of another shape show the game's height: wider ones show more at the sides, narrower ones less",
                "Las pantallas de otra forma muestran el alto del juego: las más anchas ven más por los lados, las más estrechas menos",
            ),
            ScreenAdapt::KeepWidth => self.pick(
                "Screens of another shape show the game's width: taller ones show more above and below, wider ones less",
                "Las pantallas de otra forma muestran el ancho del juego: las más altas ven más arriba y abajo, las más anchas menos",
            ),
            ScreenAdapt::Expand => self.pick(
                "Every screen shows the whole of the game's view, and more around it where it has room",
                "Todas las pantallas muestran la vista entera del juego, y más alrededor donde sobra sitio",
            ),
            ScreenAdapt::Bars => self.pick(
                "Every screen shows exactly the game's view, in the largest part of its shape; black bars fill the rest",
                "Todas las pantallas muestran exactamente la vista del juego, en la parte más grande con su forma; barras negras llenan el resto",
            ),
        }
    }

    /// The choice of the camera preview that shows it as the project's
    /// profile, `profile`, says.
    pub(crate) fn project_aspect(&self, profile: AspectProfile) -> String {
        let name = profile.name();
        match self.language {
            Language::English => format!("Project's: {name}"),
            Language::Spanish => format!("Del proyecto: {name}"),
        }
    }

    pub(crate) const fn aspect_preview_hint(&self) -> &'static str {
        self.pick(
            "See the cameras' views on screens of another shape; the project's aspect does not change",
            "Ver las vistas de las cámaras en pantallas de otra forma; el aspecto del proyecto no cambia",
        )
    }

    /// A profile's name, with the screens that have it.
    pub(crate) const fn aspect_name(&self, profile: AspectProfile) -> &'static str {
        match profile {
            AspectProfile::Wide => self.pick(
                "16:9 (monitors, televisions)",
                "16:9 (monitores, televisores)",
            ),
            AspectProfile::Laptop => {
                self.pick("16:10 (laptops, tablets)", "16:10 (portátiles, tabletas)")
            }
            AspectProfile::Classic => self.pick(
                "4:3 (old monitors, tablets)",
                "4:3 (monitores antiguos, tabletas)",
            ),
            AspectProfile::Ultrawide => self.pick("21:9 (ultrawide)", "21:9 (ultrapanorámico)"),
            AspectProfile::Square => self.pick("1:1 (square)", "1:1 (cuadrado)"),
            AspectProfile::TallPhone => {
                self.pick("9:16 (phones, upright)", "9:16 (móviles, en vertical)")
            }
            AspectProfile::TallTablet => {
                self.pick("3:4 (tablets, upright)", "3:4 (tabletas, en vertical)")
            }
        }
    }

    /// The node a camera follows.
    pub(crate) const fn camera_follow(&self) -> &'static str {
        self.pick("Follow", "Seguir a")
    }

    pub(crate) const fn follows_nothing(&self) -> &'static str {
        self.pick("Nothing", "Nada")
    }

    pub(crate) const fn camera_follow_hint(&self) -> &'static str {
        self.pick(
            "The node the camera goes after while the game plays",
            "El nodo al que la cámara persigue mientras se juega",
        )
    }

    pub(crate) const fn camera_orbit_hint(&self) -> &'static str {
        self.pick("The node the camera looks at and turns around while the game plays. The project gets the look_ input actions that turn it", "El nodo al que la cámara mira y alrededor del que gira mientras se juega. El proyecto recibe las acciones de entrada look_ que la giran")
    }

    pub(crate) const fn camera_smoothing(&self) -> &'static str {
        self.pick("Smoothing (s)", "Suavizado (s)")
    }

    pub(crate) const fn camera_follow_offset(&self) -> &'static str {
        self.pick("Follow offset", "Desfase al seguir")
    }

    pub(crate) const fn camera_dead_zone(&self) -> &'static str {
        self.pick("Dead zone", "Zona muerta")
    }

    pub(crate) const fn camera_dead_zone_hint(&self) -> &'static str {
        self.pick("Width and height of the middle of the view, where the node moves without dragging the camera", "Ancho y alto del centro de la vista, donde el nodo se mueve sin arrastrar la cámara")
    }

    pub(crate) const fn camera_limit_hint(&self) -> &'static str {
        self.pick(
            "The view never goes past it, in world units",
            "La vista nunca lo sobrepasa, en unidades del mundo",
        )
    }

    pub(crate) const fn camera_distance(&self) -> &'static str {
        self.pick("Distance", "Distancia")
    }

    pub(crate) const fn camera_turn_speed(&self) -> &'static str {
        self.pick("Turn speed", "Velocidad de giro")
    }

    pub(crate) const fn camera_turn_speed_hint(&self) -> &'static str {
        self.pick(
            "Degrees the input actions turn it in a second",
            "Grados que la giran las acciones de entrada en un segundo",
        )
    }

    pub(crate) const fn camera_mouse_sensitivity(&self) -> &'static str {
        self.pick("Mouse sensitivity", "Sensibilidad del ratón")
    }

    pub(crate) const fn camera_mouse_sensitivity_hint(&self) -> &'static str {
        self.pick("Degrees it turns for each unit the mouse moves, while the game has it captured: Input.capture_mouse(true)", "Grados que gira por cada unidad que se mueve el ratón, mientras el juego lo tiene capturado: Input.capture_mouse(true)")
    }

    /// The most a camera looks down.
    pub(crate) const fn camera_min_pitch(&self) -> &'static str {
        self.pick("Lowest pitch", "Inclinación mínima")
    }

    /// The most a camera looks up.
    pub(crate) const fn camera_max_pitch(&self) -> &'static str {
        self.pick("Highest pitch", "Inclinación máxima")
    }

    /// A node a camera follows that its scene does not have.
    pub(crate) fn node_not_in_scene(&self, name: &str) -> String {
        format!(
            "{name} ({})",
            self.pick("not in this scene", "no está en esta escena")
        )
    }

    /// The left, right, bottom and top limits of a 2D camera.
    pub(crate) const fn camera_limits(&self) -> [&'static str; 4] {
        [
            self.pick("Left limit", "Límite izquierdo"),
            self.pick("Right limit", "Límite derecho"),
            self.pick("Bottom limit", "Límite inferior"),
            self.pick("Top limit", "Límite superior"),
        ]
    }

    /// The actions that make a 3D camera look left, right, up and down.
    pub(crate) const fn camera_look_actions(&self) -> [&'static str; 4] {
        [
            self.pick("Look left action", "Acción mirar a la izquierda"),
            self.pick("Look right action", "Acción mirar a la derecha"),
            self.pick("Look up action", "Acción mirar arriba"),
            self.pick("Look down action", "Acción mirar abajo"),
        ]
    }

    pub(crate) const fn shadow_limit(&self) -> &'static str {
        self.pick("Max shadow resolution", "Resolución máxima de sombras")
    }

    pub(crate) const fn shadow_limit_hint(&self) -> &'static str {
        self.pick(
            "Lights that ask for sharper shadows cast these: lower it to spare weaker devices",
            "Las luces que pidan sombras más nítidas usan esta: bájala para aliviar a los dispositivos menos potentes",
        )
    }

    /// The Project menu's entry that opens the window of the game's
    /// shadows, and the window's title.
    pub(crate) const fn shadows_window(&self) -> &'static str {
        self.pick("Shadows…", "Sombras…")
    }

    pub(crate) const fn lights_casting_shadows(&self) -> &'static str {
        self.pick("Cast shadows", "Proyectan sombras")
    }

    pub(crate) const fn lights_casting_shadows_hint(&self) -> &'static str {
        self.pick(
            "Which kinds of lights cast shadows. Lights that set their own in the inspector do as they say",
            "Qué tipos de luces proyectan sombras. Las luces que eligen las suyas en el inspector hacen lo que dicen",
        )
    }

    pub(crate) const fn directional_lights(&self) -> &'static str {
        self.pick("Directional lights", "Luces direccionales")
    }

    pub(crate) const fn spot_lights(&self) -> &'static str {
        self.pick("Spots", "Focos")
    }

    pub(crate) const fn point_lights(&self) -> &'static str {
        self.pick("Point lights", "Luces puntuales")
    }

    pub(crate) const fn point_shadows_hint(&self) -> &'static str {
        self.pick(
            "The costliest: each draws the scene six times",
            "Las más costosas: cada una dibuja la escena seis veces",
        )
    }

    pub(crate) const fn project_resolution_hint(&self) -> &'static str {
        self.pick(
            "How sharp the shadows of lights that do not choose their own are",
            "Qué tan nítidas son las sombras de las luces que no eligen la suya",
        )
    }

    pub(crate) const fn sun_distance(&self) -> &'static str {
        self.pick("Sun shadow distance", "Distancia de sombra del sol")
    }

    pub(crate) const fn sun_distance_hint(&self) -> &'static str {
        self.pick(
            "How far from the camera the sun's shadow reaches, in world units: farther covers more with blurrier shadows",
            "Hasta qué distancia de la cámara llega la sombra del sol, en unidades del mundo: más lejos cubre más con sombras más borrosas",
        )
    }

    pub(crate) const fn shadow_resolution(&self) -> &'static str {
        self.pick("Shadow resolution", "Resolución de sombra")
    }

    /// The name of a resolution of shadows, with its texels.
    pub(crate) const fn shadow_resolution_name(
        &self,
        resolution: ShadowResolution,
    ) -> &'static str {
        match resolution {
            ShadowResolution::Low => self.pick("Low (512)", "Baja (512)"),
            ShadowResolution::Medium => self.pick("Medium (1024)", "Media (1024)"),
            ShadowResolution::High => self.pick("High (2048)", "Alta (2048)"),
            ShadowResolution::Ultra => self.pick("Ultra (4096)", "Ultra (4096)"),
        }
    }

    /// The name of a kind of light: `directional` is true for the sun's
    /// kind, false for a lamp's.
    pub(crate) const fn light_kind_name(&self, kind: LightKind) -> &'static str {
        match kind {
            LightKind::Directional => self.pick("Directional", "Direccional"),
            LightKind::Point => self.pick("Point", "Puntual"),
            LightKind::Spot => self.pick("Spot", "Foco"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_names_are_in_the_language_shown() {
        assert_eq!(
            Language::Spanish.texts().body_kind_name(BodyKind::Static),
            "Estático"
        );
        assert_eq!(
            Language::English
                .texts()
                .filter_name(TextureFilter::Pixelated),
            "Pixelated"
        );
    }
}
