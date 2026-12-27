// A character of a 3D game seen through its own eyes: the mouse, or the
// actions look_left, look_right, look_up and look_down, turn it to the sides
// and its camera up and down. It walks with left, right, up and down where it
// looks (up walks ahead), and jumps with jump only while it stands on a floor.
// The game captures the mouse; pause lets it go, and captures it again.
// Its eyes are the Camera3D under it. Without one it makes its own, and without
// a body too, a "character" one: a capsule two units tall that slides along
// walls and climbs slopes and steps. What it holds goes under the camera.
class FirstPerson3D extends Node3D {
    // How fast it walks, in units a second.
    export var speed = 5.0
    // How fast it leaves the floor when it jumps, in units a second.
    export var jump_speed = 6.0
    // How far it turns for each unit the mouse moves, in radians.
    export var mouse_sensitivity = 0.003
    // How fast the look actions turn it, in radians a second.
    export var turn_speed = 2.5
    // How far up and down it can look, in radians.
    export var max_look = 1.4
    // How high the camera it makes is over its middle, in units.
    export var eye_height = 0.7

    private var eyes: Camera3D? = null

    init() {
        super.init("FirstPerson3D")
    }

    override func start() {
        if body == null {
            body = Body.capsule("character", 2.0, 0.5)
        }
        eyes = own_camera() ?? new_camera()
        Input.capture_mouse(true)
    }

    override func update(delta: float) {
        if Input.just_pressed("pause") {
            Input.capture_mouse(!Input.is_mouse_captured())
        }
        look(Input.vector("look_left", "look_right", "look_up", "look_down") * turn_speed * delta)
        // A free mouse is for pointing, not for looking around.
        if Input.is_mouse_captured() {
            look(Input.mouse_motion() * mouse_sensitivity)
        }
        walk(Input.vector("left", "right", "up", "down"))
        const solid = body
        if solid != null && Input.just_pressed("jump") && solid.on_floor() {
            solid.velocity_y = jump_speed
        }
    }

    // Turns to look further to the right (x) and up (y), in radians.
    func look(turn: Vec2) {
        yaw -= turn.x
        const camera = eyes
        if camera != null {
            camera.pitch = (camera.pitch + turn.y).max(-max_look).min(max_look)
        }
    }

    // Walks where it looks: x to its right, y ahead.
    func walk(direction: Vec2) {
        const solid = body
        if solid != null {
            const turn = global_turn()
            solid.velocity_x = (direction.x * turn.cos() - direction.y * turn.sin()) * speed
            solid.velocity_z = (-direction.x * turn.sin() - direction.y * turn.cos()) * speed
        }
    }

    // The camera under it, if it has one.
    func own_camera() -> Camera3D? {
        for child in children() {
            if child is Camera3D {
                return child
            }
        }
        return null
    }

    // A camera at the height of its eyes, which the game is seen from.
    func new_camera() -> Camera3D {
        const camera = Camera3D("Eyes")
        camera.y = eye_height
        camera.main = true
        add_child(camera)
        return camera
    }

    // How far it is turned left or right in the world.
    func global_turn() -> float {
        var turn = yaw
        var above = parent()
        while above != null {
            if above is Node3D {
                turn += above.yaw
            }
            above = above.parent()
        }
        return turn
    }
}

// Without a window no action is held and the mouse never moves, so it is told
// where to look and walk.
class Main {
    static func main() {
        const hero = FirstPerson3D()
        hero.start()
        hero.update(0.25)
        const solid = hero.body
        if solid != null {
            Debug.print(solid.kind + " " + solid.shape + " " + solid.height.to_string())
        }
        Debug.print("captured: " + Input.is_mouse_captured().to_string())
        const eyes = hero.own_camera()
        if eyes == null {
            Debug.print("no camera")
            return
        }
        Debug.print(eyes.name + " " + eyes.y.to_string() + " " + eyes.main.to_string())
        Main.report(hero, eyes)

        // Ahead is -z until it turns, and its right is +x.
        hero.walk(Vec2(0.0, 1.0))
        Main.report(hero, eyes)
        hero.walk(Vec2(1.0, 0.0))
        Main.report(hero, eyes)

        // Looking to the right and up: ahead is +x, as flat as before.
        hero.look(Vec2(1.5707963, 0.5))
        hero.walk(Vec2(0.0, 1.0))
        Main.report(hero, eyes)

        // It never looks further up or down than its stops.
        hero.look(Vec2(0.0, 9.0))
        Main.report(hero, eyes)
        hero.look(Vec2(0.0, -9.0))
        Main.report(hero, eyes)

        // Turned back by what it stands on, ahead is -z again.
        const platform = Node3D("Platform")
        platform.yaw = 1.5707963
        platform.add_child(hero)
        hero.walk(Vec2(0.0, 1.0))
        Main.report(hero, eyes)

        // A body and a camera of its own are kept.
        const rolling = FirstPerson3D()
        rolling.body = Body.sphere("dynamic", 0.5)
        rolling.add_child(Node3D("Model"))
        rolling.add_child(Camera3D("Helmet"))
        rolling.start()
        Debug.print((rolling.body?.shape ?? "none") + " " + (rolling.own_camera()?.name ?? "none") + " " + rolling.children().length().to_string())
    }

    // The velocity, the turn and how far up it looks, in hundredths.
    static func report(hero: FirstPerson3D, eyes: Camera3D) {
        const solid = hero.body
        if solid != null {
            Debug.print(Main.hundredths(solid.velocity_x) + " " + Main.hundredths(solid.velocity_z) + " " + Main.hundredths(hero.yaw) + " " + Main.hundredths(eyes.pitch))
        }
    }

    // Adding 0.0 leaves no negative zero to write.
    static func hundredths(value: float) -> string {
        return ((value * 100.0).round() + 0.0).to_string()
    }
}
