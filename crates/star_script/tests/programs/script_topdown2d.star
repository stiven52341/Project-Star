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

// Without a window no action is held: it makes its body without gravity
// and stands still. A body of its own is kept, without gravity too.
class Main {
    static func main() {
        const walker = TopDown2D()
        walker.start()
        walker.update(0.25)
        const solid = walker.body
        if solid != null {
            Debug.print(solid.kind + " " + solid.shape + " " + solid.fixed_rotation.to_string() + " " + solid.gravity_scale.to_string())
            Debug.print(solid.velocity.to_string())
        }

        const rolling = TopDown2D()
        rolling.body = Body.circle("dynamic", 0.5)
        rolling.start()
        Debug.print(rolling.name + " " + (rolling.body?.shape ?? "none") + " " + (rolling.body?.gravity_scale ?? 1.0).to_string() + " " + rolling.speed.to_string())
    }
}
