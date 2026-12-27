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
