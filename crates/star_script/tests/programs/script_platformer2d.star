// A character of a platform game: it runs with the actions left and right,
// and jumps with jump only while it stands on a floor. Gravity pulls it down.
// Its image goes in a Sprite under it. Without a body of its own it makes a
// capsule that does not turn and does not stick to walls.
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
            const capsule = Body.capsule("dynamic", 1.0, 0.25)
            capsule.fixed_rotation = true
            capsule.friction = 0.0
            body = capsule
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

// Without a window no action is held and nothing is simulated: it makes its
// body, stays still and is on no floor, so it does not jump.
class Main {
    static func main() {
        const player = Platformer2D()
        player.start()
        player.update(0.25)
        const solid = player.body
        if solid != null {
            Debug.print(solid.kind + " " + solid.shape + " " + solid.height.to_string() + " " + solid.radius.to_string())
            Debug.print(solid.fixed_rotation.to_string() + " " + solid.friction.to_string() + " " + solid.gravity_scale.to_string())
            Debug.print(solid.velocity_x.to_string() + " " + solid.velocity_y.to_string() + " " + solid.on_floor().to_string())
        }

        // A body of its own is kept.
        const crate_player = Platformer2D()
        crate_player.body = Body.rectangle("dynamic", 1.0, 2.0)
        crate_player.start()
        Debug.print(crate_player.name + " " + (crate_player.body?.shape ?? "none") + " " + player.speed.to_string() + " " + player.jump_speed.to_string())
    }
}
