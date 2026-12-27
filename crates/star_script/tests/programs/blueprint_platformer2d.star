// Translated from a blueprint: change the blueprint, not this code.
class Platformer2D extends Node {
    @tooltip("How fast it runs, in units a second.")
    export var speed = 5.0
    @tooltip("How fast it leaves the floor when it jumps, in units a second.")
    export var jump_speed = 7.0

    init() {
        super.init("Platformer2D")
    }

    override func start() {
        const present_2 = body
        if present_2 == null {
            const capsule_4 = Body.capsule("character", 1.0, 0.25)
            body = capsule_4
        }
    }

    override func update(delta: float) {
        const present_2 = body
        if present_2 != null {
            present_2.velocity_x = Input.axis("left", "right") * speed
            if Input.just_pressed("jump") && present_2.on_floor() {
                present_2.velocity_y = jump_speed
            }
        }
    }
}

// Without a window no action is held and nothing is simulated: it makes its
// body and stays still.
class Main {
    static func main() {
        const player = Platformer2D()
        player.start()
        player.update(0.25)
        const solid = player.body
        if solid != null {
            Debug.print(solid.kind + " " + solid.shape + " " + solid.height.to_string() + " " + solid.radius.to_string())
            Debug.print(solid.gravity_scale.to_string() + " " + solid.velocity_x.to_string() + " " + solid.velocity_y.to_string())
        }

        // A body of its own is kept, and one without a body stays without it.
        const crate_player = Platformer2D()
        crate_player.body = Body.rectangle("dynamic", 1.0, 2.0)
        crate_player.start()
        Debug.print((crate_player.body?.shape ?? "none") + " " + (crate_player.body?.gravity_scale ?? -1.0).to_string())
        crate_player.body = null
        crate_player.update(0.25)
        Debug.print((crate_player.body == null).to_string())
    }
}
