// A character of a platform game: it runs with the actions left and right,
// and jumps with jump only while it stands on a floor. Gravity pulls it down.
// Its image goes in a Sprite under it. Without a body of its own it makes a
// "character" one: a capsule that slides along walls and climbs steps.
class Platformer2D extends Node {
    // How fast it runs, in units a second.
    export var speed = 5.0
    // How fast it leaves the floor when it jumps, in units a second.
    export var jump_speed = 7.0

    init() {
        super.init("Platformer2D")
    }

    override func start() {
        if body == null {
            body = Body.capsule("character", 1.0, 0.25)
        }
    }

    override func update(delta: float) {
        const solid = body
        if solid != null {
            solid.velocity_x = Input.axis("left", "right") * speed
            if Input.just_pressed("jump") && solid.on_floor() {
                solid.velocity_y = jump_speed
            }
        }
    }
}
