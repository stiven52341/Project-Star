//! Tests of the shape of the generated code. Whether it compiles and runs
//! as expected is tested end to end in `tests/end_to_end.rs`.

use super::EntryPoint;
use crate::compile_source;

/// How games hand themselves to `star_script_engine`, which shares their
/// input, runs their nodes and coroutines each frame, mirrors them in the
/// engine's world and lets them load scenes and play sounds.
const RUN_BY_THE_ENGINE: &str =
    "::star_script_engine::game::run::<crate::classes::Host_>(app_, &ACTION_NAMES_, || {";

fn rust(source: &str) -> String {
    match compile_source(source) {
        Ok(program) => program.code,
        Err(errors) => {
            let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
            panic!("compile errors: {messages:#?}");
        }
    }
}

#[test]
fn each_class_gets_a_module() {
    let code = rust("class Player { var lives = 3 }\nclass Enemy {}");

    assert!(code.contains("pub mod Player {"));
    assert!(code.contains("pub mod Enemy {"));
    assert!(code.contains("pub lives: ::star_script_runtime::Field<i32>,"));
}

#[test]
fn rust_keywords_are_escaped() {
    let code = rust("class struct { var type = 1\n func fn(None: int) {} }");

    assert!(code.contains("pub mod r#struct {"));
    assert!(code.contains("pub r#type: "));
    assert!(code.contains("pub fn r#fn(this_: &Ref, None_: i32)"));
}

#[test]
fn subclasses_extend_the_trait_of_their_base() {
    let code = rust("class A { func f() {} }\nclass B extends A { override func f() {} }");

    assert!(code.contains("pub trait Object: crate::classes::A::Object + HasFields {"));
    assert!(code.contains("crate::classes::B::Methods::f(&(self as crate::classes::B::Ref))"));
}

#[test]
fn integers_wrap_around() {
    let code = rust("class A { func f(a: int) -> int { return a * 2 + 1 } }");

    assert!(code.contains("((a).wrapping_mul(2_i32)).wrapping_add(1_i32)"));
}

#[test]
fn each_integer_type_has_its_rust_width() {
    let code = rust(
        "class A { func f(small: short, big: bigint) -> short {
             const lowest: short = -32768
             return big as short + lowest + small
         }
         var count = 0 }",
    );

    assert!(code.contains("small: i16, big: i64) -> i16"));
    assert!(code.contains("(-32768_i16)"));
    assert!(code.contains("((big) as i16)"));
    assert!(code.contains("pub count: ::star_script_runtime::Field<i32>,"));
}

#[test]
fn numbers_widen_with_as() {
    let code = rust(
        "class A { func f(small: short, count: int) -> double {
             var total: bigint = small
             const precise: double = 0.5
             return precise + count
         } }",
    );

    assert!(code.contains("((small) as i64)"));
    assert!(code.contains("0.5_f64"));
    assert!(code.contains("((count) as f64)"));
}

#[test]
fn entry_point_calls_static_main() {
    let code = rust("class Main { static func main() { Debug.print(\"hola\") } }");

    assert!(code.contains("pub fn main() {"));
    assert!(code.contains("crate::classes::Main::Methods::main();"));
}

#[test]
fn programs_without_main_have_no_entry_point() {
    assert!(!rust("class A {}").contains("pub fn main"));
}

#[test]
fn only_one_class_can_have_main() {
    let errors =
        compile_source("class A { static func main() {} }\nclass B { static func main() {} }")
            .expect_err("two entry points");

    assert!(
        errors[0]
            .to_string()
            .starts_with("a program starts in one place")
    );
}

#[test]
fn generated_code_has_no_license_notice() {
    // Generated code belongs to the game's author (CLAUDE.md 3.6).
    assert!(!rust("class A {}").contains("GPL"));
}

#[test]
fn games_run_in_the_engine() {
    let program = compile_source(
        "class Base extends Game {}\nclass MyGame extends Base { override func update(delta: float) { quit() } }",
    )
    .expect("valid program");

    assert_eq!(program.entry_point, EntryPoint::Game);
    assert!(program.uses_engine());
    assert!(program.code.contains("crate::classes::MyGame::new()"));
    assert!(program.code.contains(".with_title(\"MyGame\")"));
}

#[test]
fn programs_without_a_game_play_the_main_scene() {
    let settings = crate::GameSettings {
        actions: Vec::new(),
        main_scene: Some(crate::MainScene {
            path: "scenes/level.scene".to_owned(),
            title: "Space Game".to_owned(),
        }),
        ..Default::default()
    };

    let empty = crate::compile_source_with("", &settings).expect("valid program");
    let with_game =
        crate::compile_source_with("class MyGame extends Game {}", &settings).expect("valid");

    assert_eq!(empty.entry_point, EntryPoint::MainScene);
    assert!(empty.uses_engine());
    assert!(
        empty
            .code
            .contains("main_scene_game_(\"scenes/level.scene\")?")
    );
    assert!(empty.code.contains(".with_title(\"Space Game\")"));
    assert_eq!(with_game.entry_point, EntryPoint::Game);
}

#[test]
fn games_cast_their_shadows_as_the_project_says() {
    let shadowed = crate::GameSettings {
        shadows: crate::ProjectShadows {
            directional: true,
            max_resolution: 1024,
            sun_distance: 80.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let game = "class MyGame extends Game {}";
    let code = crate::compile_source_with(game, &shadowed)
        .expect("valid program")
        .code;
    let plain = rust(game);

    for part in [
        ".with_shadows(::star_engine::prelude::ShadowSettings::default()",
        ".with_directional(true).with_point(false).with_spot(false)",
        "ShadowResolution::from_texels(1024).unwrap_or(",
        ".with_sun_distance(80.0_f32)",
    ] {
        assert!(code.contains(part), "{part}\n{code}");
    }
    assert!(!plain.contains("with_shadows"));
}

#[test]
fn games_open_their_window_with_the_project_s_aspect() {
    let upright = crate::GameSettings {
        aspect: crate::AspectProfile::TallPhone,
        ..Default::default()
    };

    let game = "class MyGame extends Game {}";
    let tall = crate::compile_source_with(game, &upright).expect("valid program");
    let wide = rust(game);

    assert!(tall.code.contains(".with_aspect(9, 16)"), "{}", tall.code);
    assert!(!wide.contains("with_aspect"));
}

#[test]
fn games_adapt_to_other_screens_as_the_project_says() {
    let expanding = crate::GameSettings {
        adapt: crate::ScreenAdapt::Expand,
        ..Default::default()
    };

    let game = "class MyGame extends Game {}";
    let expanded = crate::compile_source_with(game, &expanding).expect("valid program");
    let kept = rust(game);

    assert!(
        expanded
            .code
            .contains(".with_fit_mode(::star_engine::prelude::FitMode::Expand)"),
        "{}",
        expanded.code
    );
    assert!(!kept.contains("with_fit_mode"));
}

#[test]
fn console_programs_do_not_need_the_engine() {
    let program = compile_source("class A { static func main() {} }").expect("valid program");

    assert_eq!(program.entry_point, EntryPoint::Main);
    assert!(!program.uses_engine());
}

#[test]
fn a_program_has_one_entry_point() {
    let errors = compile_source("class G extends Game {}\nclass A { static func main() {} }")
        .expect_err("two entry points");

    assert!(
        errors[0]
            .to_string()
            .starts_with("a program starts in one place")
    );
}

#[test]
fn games_cannot_need_arguments() {
    let errors =
        compile_source("class G extends Game { var n: int\n init(n: int) { self.n = n } }")
            .expect_err("game with parameters");

    assert_eq!(
        errors[0].to_string(),
        "the game `G` must be creatable without arguments: its `init` cannot have parameters"
    );
}

fn game_with_jump_action() -> super::GeneratedProgram {
    let settings = crate::GameSettings {
        actions: vec![crate::InputAction {
            name: "jump".into(),
            bindings: vec!["Space".into(), "GamepadSouth".into()],
        }],
        main_scene: None,
        ..Default::default()
    };
    crate::compile_source_with(
        "class G extends Game {\n override func update(delta: float) {\n \
         if Input.just_pressed(\"jump\") { quit() }\n }\n}",
        &settings,
    )
    .expect("valid program")
}

#[test]
fn games_build_the_action_map_of_the_project() {
    let code = game_with_jump_action().code;

    assert!(code.contains("const ACTION_NAMES_: [&str; 1] = [\"jump\"];"));
    assert!(
        code.contains("actions_.add(\"jump\", &[\"Space\".parse()?, \"GamepadSouth\".parse()?])?;")
    );
    assert!(code.contains(".with_actions(actions_)"));
}

#[test]
fn input_calls_read_the_shared_action_state() {
    let code = game_with_jump_action().code;

    assert!(code.contains("::star_script_runtime::input::action_state(\"jump\").just_pressed"));
    assert!(code.contains(RUN_BY_THE_ENGINE));
}

#[test]
fn axes_read_two_actions() {
    let code = rust(
        "class G extends Game {\n var left = \"left\"\n var right = \"right\"\n \
         override func update(delta: float) { Debug.print(Input.axis(left, right).to_string()) }\n}",
    );

    assert!(code.contains("::star_script_runtime::input::axis(&("));
}

#[test]
fn computed_action_names_are_borrowed() {
    let code = rust(
        "class G extends Game {\n var name = \"jump\"\n \
         override func update(delta: float) { if Input.is_down(name) { quit() } }\n}",
    );

    assert!(code.contains("::star_script_runtime::input::action_state(&("));
}

#[test]
fn games_without_actions_have_an_empty_map() {
    let code = rust("class G extends Game {}");

    assert!(code.contains("const ACTION_NAMES_: [&str; 0] = [];"));
}

#[test]
fn scripts_extend_the_engine_nodes() {
    let code = rust(
        "class Ship extends Sprite {\n init() { super.init(\"Ship\", \"ship.png\") }\n \
         override func update(delta: float) { x += delta }\n}",
    );

    assert!(code.contains("pub mod Node {"));
    assert!(code.contains("pub mod Sprite {"));
    assert!(code.contains("pub trait Object: crate::classes::Sprite::Object + HasFields {"));
    assert!(code.contains("crate::classes::Sprite::init_("));
    assert!(code.contains("pub Node: crate::classes::Node::Fields,"));
    assert!(code.contains("crate::classes::Node::HasFields::fields(&**this_).x"));
}

#[test]
fn games_run_the_code_of_their_nodes_and_mirror_them() {
    let code =
        rust("class G extends Game {\n override func start() { add_child(Node(\"Level\")) }\n}");

    assert!(code.contains(RUN_BY_THE_ENGINE));
    assert!(
        code.contains("crate::classes::Node::Object::update(::std::rc::Rc::clone(node), delta);")
    );
    assert!(
        code.contains("crate::classes::Game::Object::update(::std::rc::Rc::clone(game), delta);")
    );
}

#[test]
fn games_show_the_colors_of_their_sprites_and_background() {
    let code = rust(
        "class G extends Game {\n override func start() {\n \
         background = Color(0.0, 0.0, 0.2, 1.0)\n }\n}",
    );

    assert!(code.contains("pub mod Color {"));
    assert!(code.contains("crate::classes::Color::new(0.0_f32, 0.0_f32, 0.2_f32, 1.0_f32)"));
    assert!(code.contains("crate::classes::Color::HasFields::fields(&**color).channels()"));
}

#[test]
fn games_are_drawn_from_their_camera() {
    let code = rust(
        "class G extends Game {\n override func start() {\n \
         const eye = Camera2D(\"Eye\")\n add_child(eye)\n camera = eye\n }\n}",
    );

    assert!(code.contains("pub mod Camera2D {"));
    assert!(code.contains("type Camera2D = crate::classes::Camera2D::Ref;"));
    assert!(code.contains("crate::AnyObject::Camera2D(::std::rc::Rc::clone(node))"));
}

#[test]
fn games_share_the_pointer_seen_from_their_camera() {
    let code = rust(
        "class G extends Game {\n override func update(delta: float) {\n \
         if Input.has_pointer() { Debug.print(Input.pointer_x().to_string()) }\n }\n}",
    );

    assert!(code.contains(RUN_BY_THE_ENGINE));
    assert!(code.contains("::star_script_runtime::input::pointer().is_present"));
    assert!(code.contains("::star_script_runtime::input::pointer().x"));
}

#[test]
fn games_read_scenes_through_the_engine() {
    let code = rust(
        "class G extends Game {\n override func start() {\n \
         const level = Scene.load(\"one.scene\")\n }\n}",
    );

    assert!(code.contains("pub mod Scene {"));
    assert!(code.contains("crate::classes::Scene::load("));
    assert!(code.contains(RUN_BY_THE_ENGINE));
}

#[test]
fn games_move_bodies_with_the_engine() {
    let code = rust(
        "class G extends Game {\n override func start() {\n const ball = Node(\"Ball\")\n \
         ball.body = Body.circle(\"dynamic\", 0.5)\n ball.body?.apply_impulse(1.0, 0.0)\n \
         add_child(ball)\n }\n}",
    );

    assert!(code.contains("pub mod Body {"));
    assert!(code.contains("crate::classes::Body::circle("));
    assert!(code.contains("crate::classes::Body::HasFields::fields(&**body)"));
}

#[test]
fn games_mirror_their_3d_nodes() {
    let code = rust(
        "class G extends Game {\n override func start() {\n const eye = Camera3D(\"Eye\")\n \
         camera_3d = eye\n const crate_mesh = Mesh(\"Crate\", \"cube\")\n \
         crate_mesh.body = Body.box(\"static\", 1.0, 1.0, 1.0)\n crate_mesh.look_at(1.0, 0.0, 0.0)\n \
         add_child(crate_mesh)\n add_child(Light(\"Sun\", \"directional\"))\n }\n}",
    );

    for module in ["Node3D", "Mesh", "Light", "Camera3D"] {
        assert!(code.contains(&format!("pub mod {module} {{")), "{module}");
    }
    assert!(code.contains("crate::classes::Body::box_("));
    for class in ["Mesh", "Light", "Camera3D", "Node3D"] {
        assert!(code.contains(&format!(
            "crate::AnyObject::{class}(::std::rc::Rc::clone(node))"
        )));
    }
}

#[test]
fn games_play_sounds_through_the_engine() {
    let code = rust(
        "class G extends Game {\n var jump = Sound.load(\"jump.wav\")\n \
         override func start() {\n jump?.play()\n Audio.set_volume(0.5)\n }\n}",
    );

    assert!(code.contains("pub mod Sound {"));
    assert!(code.contains("crate::classes::Sound::load("));
    assert!(code.contains("::star_script_runtime::audio::set_volume(0.5_f32)"));
    assert!(code.contains(RUN_BY_THE_ENGINE));
}

#[test]
fn scenes_create_the_node_classes_that_need_no_arguments() {
    let code = rust(
        "class Rock extends Sprite {\n init() { super.init(\"Rock\", \"rock.png\") }\n}\n\
         class Big extends Node {\n init(size: float) { super.init(\"Big\") }\n}\n\
         class Score {}",
    );

    assert!(code.contains("\"Rock\" => ::std::result::Result::Ok(crate::classes::Rock::new()),"));
    assert!(code.contains("its `init` needs arguments"));
    assert!(code.contains("`Score` is not a node: it does not extend `Node`"));
    assert!(code.contains("there is no class"));
}

#[test]
fn other_engine_classes_cannot_be_extended() {
    let errors = compile_source(
        "class Paint extends Color {\n init() { super.init(1.0, 1.0, 1.0, 1.0) }\n}",
    )
    .expect_err("engine base");
    assert_eq!(
        errors[0].to_string(),
        "classes cannot inherit from the engine class `Color` yet"
    );

    let errors = compile_source("class Arrow extends Vec2 {\n init() { super.init(1.0, 0.0) }\n}")
        .expect_err("engine base");
    assert_eq!(
        errors[0].to_string(),
        "classes cannot inherit from the engine class `Vec2` yet"
    );

    let errors = compile_source("class Loud extends Sound {}").expect_err("engine base");
    assert_eq!(
        errors[0].to_string(),
        "classes cannot inherit from the engine class `Sound` yet"
    );

    let errors = compile_source("class Loud extends Debug {}").expect_err("engine base");

    assert_eq!(
        errors[0].to_string(),
        "classes cannot inherit from the engine class `Debug` yet"
    );
}

#[test]
fn async_methods_are_tasks_of_their_object() {
    let code = rust(
        "class Lamp {\n async func glow() -> int { await Time.wait(1.0)\n return 2 }\n}\n\
         class Bat extends Node {\n init() { super.init(\"Bat\") }\n async func flap() { await Time.next_frame() }\n}",
    );

    assert!(
        code.contains("fn glow(self: ::std::rc::Rc<Self>) -> ::star_script_runtime::Task<i32>;")
    );
    assert!(code.contains("::star_script_runtime::Task::new(async move {"));
    assert!(code.contains("(::star_script_runtime::tasks::wait(1.0_f32)).await;"));
    // A node's coroutines end when it leaves the game's tree.
    assert!(code.contains("}, move || crate::classes::Node::in_tree_(&node_))"));
}

#[test]
fn async_calls_alone_start_coroutines() {
    let code = rust(
        "class Lamp {\n async func glow() {}\n func start(other: Lamp?) {\n glow()\n other?.glow()\n }\n}",
    );

    assert!(
        code.contains("::star_script_runtime::tasks::start(crate::classes::Lamp::Object::glow(")
    );
    assert!(code.contains("if let ::std::option::Option::Some(task_) = match other.clone() {"));
}

#[test]
fn games_move_the_clock_and_resume_coroutines_each_frame() {
    let code = rust("class G extends Game {}");

    assert!(code.contains(RUN_BY_THE_ENGINE));
}

#[test]
fn async_main_runs_until_its_coroutines_finish() {
    let code = rust("class M {\n static async func main() { await Time.wait(0.1) }\n}");

    assert!(
        code.contains("::star_script_runtime::tasks::start(crate::classes::M::Methods::main());")
    );
    assert!(code.contains("::star_script_runtime::tasks::run_until_finished();"));
}

#[test]
fn awaited_parallel_functions_run_on_other_threads_with_copies() {
    let code = rust(
        "class P {\n parallel static func f(n: int, values: [int]) -> int { return g(n) }\n \
         parallel static func g(n: int) -> int { return n }\n \
         static async func main() { Debug.print((await f(1, [2])).to_string()) }\n}",
    );

    assert!(code.contains(
        "::star_script_runtime::parallel::run((::star_script_runtime::Plain::send(&1_i32), \
         ::star_script_runtime::Plain::send(&::star_script_runtime::List::from_vec(::std::vec![2_i32])),), \
         |(argument0_, argument1_,)| crate::classes::P::Methods::f(\
         ::star_script_runtime::Plain::receive(argument0_), ::star_script_runtime::Plain::receive(argument1_)))"
    ));
    // Inside a parallel function, others are called directly.
    assert!(code.contains("return crate::classes::P::Methods::g(n);"));
}

#[test]
fn not_null_values_are_checked_while_running() {
    let code = rust(
        "class Main {\n static func main() {\n var lives: int? = 3\n Debug.print((lives! + 1).to_string())\n }\n}",
    );
    assert!(code.contains("::star_script_runtime::not_null("), "{code}");
}

#[test]
fn checked_fields_and_vars_are_checked_again_when_read() {
    let code = rust(
        "class Enemy {\n func hit() { }\n}\nclass Arena {\n var enemy: Enemy? = null\n func fight() {\n if enemy != null { enemy.hit() }\n var other: Enemy? = enemy\n if other != null { other.hit() }\n const last = enemy\n if last != null { last.hit() }\n }\n}",
    );
    assert!(
        code.contains("::star_script_runtime::still_checked("),
        "{code}"
    );
    assert!(code.contains(", \"enemy\")"), "{code}");
    assert!(code.contains(", \"other\")"), "{code}");
    assert!(code.contains("::star_script_runtime::proven("), "{code}");
}

#[test]
fn vectors_are_objects_of_the_runtime() {
    let code = rust(
        "class Main {\n static func main() {\n const a = Vec2(1.0, 2.0)\n Debug.print(a.copy().to_string())\n }\n}",
    );
    assert!(
        code.contains("::star_script_runtime::vectors::Vec2Fields"),
        "{code}"
    );
    assert!(code.contains("crate::classes::Vec2::new("), "{code}");
}

#[test]
fn vector_constants_are_new_vectors_and_methods_go_through_the_object() {
    let code = rust(
        "class Main {\n static func main() {\n const a = Vec2.LEFT\n Debug.print(a.rotated(1.0).length())\n }\n}",
    );
    assert!(
        code.contains("crate::classes::Vec2::new(-1.0_f32, 0.0_f32)"),
        "{code}"
    );
    assert!(
        code.contains("crate::classes::Vec2::Object::rotated("),
        "{code}"
    );
    assert!(
        code.contains("crate::classes::Vec2::Object::length("),
        "{code}"
    );
}

#[test]
fn vector_properties_read_and_write_the_node_s_fields() {
    let code = rust(
        "class Main {\n static func main() {\n const node = Node(\"a\")\n node.position += Vec2.UP\n }\n}",
    );
    assert!(
        code.contains("crate::classes::Vec2::new(crate::classes::Node::HasFields::fields(&*(owner_)).x.get(), crate::classes::Node::HasFields::fields(&*(owner_)).y.get())"),
        "{code}"
    );
    assert!(code.contains(".x.set(components_[0]);"), "{code}");
    assert!(code.contains(".y.set(components_[1]);"), "{code}");
}

#[test]
fn vector_arithmetic_calls_the_vector_module() {
    let code = rust(
        "class Main {\n static func main() {\n var a = Vec2(1.0, 2.0)\n a += a * 2\n const b = -(0.5 * a) / 2.0 - a\n }\n}",
    );
    for function in ["plus_(", "times_(", "negated_(", "divided_(", "minus_("] {
        assert!(
            code.contains(&format!("crate::classes::Vec2::{function}")),
            "{code}"
        );
    }
}
