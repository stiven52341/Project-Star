// A character seen from above: it walks in eight directions with the actions
// left, right, up and down, no faster diagonally, and stops when they are
// released. Nothing pulls it down. Its image goes in a Sprite under it.
// Without a body of its own it makes a capsule that does not turn.
class TopDown2D extends Node {
    // How fast it walks, in units a second.
    export var speed = 4.0

    init() {
        super.init("TopDown2D")
    }

    override func start() {
        if body == null {
            const capsule = Body.capsule("dynamic", 1.0, 0.25)
            capsule.fixed_rotation = true
            body = capsule
        }
        const solid = body
        if solid != null {
            solid.gravity_scale = 0.0
        }
    }

    override func update(delta: float) {
        const solid = body
        if solid != null {
            solid.velocity = Input.vector("left", "right", "up", "down") * speed
        }
    }
}
