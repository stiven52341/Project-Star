// A character of a 3D game: it walks with the actions left, right, up and
// down as the game's 3D camera sees them (up walks away from it), and jumps
// with jump only while it stands on a floor. Gravity pulls it down.
// What it looks like goes in 3D nodes under it, which turn to face where it
// walks. The character itself never turns, so its camera can be under it too.
// Without a body of its own it makes a "character" one: a capsule two units
// tall that slides along walls and climbs slopes and steps.
// When the game has no 3D camera it makes one that turns around it with the
// mouse, which the game captures, or with the actions look_left, look_right,
// look_up and look_down; pause lets the mouse go, and captures it again. A
// main camera that follows it is used the same way.
class Character3D extends Node3D {
    // How fast it walks, in units a second.
    export var speed = 5.0
    // How fast it leaves the floor when it jumps, in units a second.
    export var jump_speed = 6.0
    // How far the camera it makes is from it, in units.
    export var camera_distance = 5.0
    // How high over its middle that camera looks, in units.
    export var camera_height = 0.7

    private var orbit: Camera3D? = null

    init() {
        super.init("Character3D")
    }

    override func start() {
        if body == null {
            body = Body.capsule("character", 2.0, 0.5)
        }
        find_camera()
    }

    override func update(delta: float) {
        if orbit != null && Input.just_pressed("pause") {
            Input.capture_mouse(!Input.is_mouse_captured())
        }
        walk(Input.vector("left", "right", "up", "down"))
        const solid = body
        if solid != null && Input.just_pressed("jump") && solid.on_floor() {
            solid.velocity_y = jump_speed
        }
    }

    // Takes the game's camera if it follows the character, or makes one if
    // there is none, once all of the game has started: its camera may start
    // after the character.
    private async func find_camera() {
        await Time.next_frame()
        const seen_from = Scene.camera_3d()
        if seen_from == null {
            const camera = orbit_camera()
            add_child(camera)
            orbit = camera
        } else if seen_from.follow == name {
            orbit = seen_from
        }
        if orbit != null {
            Input.capture_mouse(true)
        }
    }

    // A camera that turns around the character, seen a little from above.
    func orbit_camera() -> Camera3D {
        const camera = Camera3D("Orbit")
        camera.follow = name
        camera.follow_y = camera_height
        camera.distance = camera_distance
        camera.pitch = -0.3
        camera.main = true
        return camera
    }

    // Walks where the player points: x to the right, y away from the camera.
    func walk(direction: Vec2) {
        // Without a 3D camera, "away" is where the character looks.
        var view: Node3D = self
        const camera = Scene.camera_3d()
        if camera != null {
            view = camera
        }
        const turn = global_turn(view)
        const across = direction.x * turn.cos() - direction.y * turn.sin()
        const along = -direction.x * turn.sin() - direction.y * turn.cos()
        const solid = body
        if solid != null {
            solid.velocity_x = across * speed
            solid.velocity_z = along * speed
        }
        if direction != Vec2.ZERO {
            face((-across).atan2(-along) - global_turn(self))
        }
    }

    // Turns what the character looks like, but not a camera under it.
    func face(turn: float) {
        for child in children() {
            if child is Node3D && !(child is Camera3D) {
                child.yaw = turn
            }
        }
    }

    // How far a node is turned left or right in the world.
    func global_turn(node: Node3D) -> float {
        var turn = node.yaw
        var above = node.parent()
        while above != null {
            if above is Node3D {
                turn += above.yaw
            }
            above = above.parent()
        }
        return turn
    }
}

// Without a window no action is held, so it is told where to walk.
class Main {
    static async func main() {
        const hero = Character3D()
        const model = Node3D("Model")
        const eye = Camera3D("Eye")
        hero.add_child(model)
        hero.add_child(eye)
        hero.start()
        hero.update(0.25)
        const solid = hero.body
        if solid != null {
            Debug.print(solid.kind + " " + solid.shape + " " + solid.height.to_string() + " " + solid.fixed_rotation.to_string())
        }
        Main.report(hero, model)

        // Without a camera it walks where it looks: -z.
        hero.walk(Vec2(0.0, 1.0))
        Main.report(hero, model)
        hero.walk(Vec2(1.0, 0.0))
        Main.report(hero, model)

        // Standing still, it keeps looking where it walked.
        hero.walk(Vec2.ZERO)
        Main.report(hero, model)

        // Turned to the left with what it stands on, "away" is -x.
        const platform = Node3D("Platform")
        platform.yaw = 1.0
        platform.add_child(hero)
        hero.yaw = 0.5707963
        hero.walk(Vec2(0.0, 1.0))
        Main.report(hero, model)

        // In a game, the camera says where "away" is: here towards +x.
        const game = Game()
        game.camera_3d = eye
        eye.yaw = -3.1415927
        hero.walk(Vec2(0.0, 1.0))
        Main.report(hero, model)
        Debug.print((eye.yaw < -3.0).to_string() + " " + hero.name + " " + hero.speed.to_string() + " " + hero.jump_speed.to_string())

        // A body of its own is kept.
        const rolling = Character3D()
        rolling.body = Body.sphere("dynamic", 0.5)
        rolling.start()
        Debug.print(rolling.body?.shape ?? "none")

        // The game has a camera, so nobody makes another. Only what is in its
        // tree goes on after a wait.
        game.add_child(platform)
        game.add_child(rolling)
        await Time.next_frame()
        await Time.next_frame()
        Main.report_camera(hero)
        Main.report_camera(rolling)

        // One that follows the character is taken as its own.
        const followed = Character3D()
        followed.name = "Followed"
        eye.follow = "Followed"
        game.add_child(followed)
        followed.start()
        await Time.next_frame()
        await Time.next_frame()
        Main.report_camera(followed)
        Input.capture_mouse(false)

        // Without one, the character makes it and the mouse is captured.
        game.camera_3d = null
        const alone = Character3D()
        alone.name = "Alone"
        alone.camera_distance = 8.0
        game.add_child(alone)
        alone.start()
        Main.report_camera(alone)
        await Time.next_frame()
        await Time.next_frame()
        Main.report_camera(alone)
        for child in alone.children() {
            if child is Camera3D {
                Debug.print(child.name + " " + child.follow + " " + child.distance.to_string() + " " + child.follow_y.to_string() + " " + child.main.to_string())
            }
        }
    }

    static func report_camera(hero: Character3D) {
        Debug.print(hero.children().length().to_string() + " under it, captured " + Input.is_mouse_captured().to_string())
    }

    // The velocity and the turn of the model, in hundredths.
    static func report(hero: Character3D, model: Node3D) {
        const solid = hero.body
        if solid != null {
            Debug.print(Main.hundredths(solid.velocity_x) + " " + Main.hundredths(solid.velocity_z) + " " + Main.hundredths(model.yaw))
        }
    }

    // Adding 0.0 leaves no negative zero to write.
    static func hundredths(value: float) -> string {
        return ((value * 100.0).round() + 0.0).to_string()
    }
}
