// A ball that falls on a floor loaded from a scene, and closes the game
// when it stands on it.
class Ball extends Node {
    init() {
        super.init("Ball")
        body = Body.circle("dynamic", 0.5)
    }
}

class PhysicsGame extends Game {
    var frames = 0
    var landed = false
    var ball = Ball()

    override func start() {
        const floor = Scene.load("levels/floor.scene")
        if floor != null {
            add_child(floor)
            const solid = floor.body
            if solid != null {
                Debug.print(solid.kind + " " + solid.shape + " " + solid.width.to_string())
            }
        }
        add_child(ball)
    }

    override func update(delta: float) {
        frames += 1
        const solid = ball.body
        if solid != null {
            if frames == 1 {
                Debug.print("in the air: " + solid.on_floor().to_string())
            }
            for other in solid.just_touched() {
                Debug.print("landed on " + other.name + " " + (ball.y < 0.0).to_string())
                landed = true
            }
            if landed && solid.on_floor() {
                const sides = solid.on_wall().to_string() + " " + solid.on_ceiling().to_string()
                Debug.print("on floor, wall, ceiling: true " + sides)
                quit()
            }
        }
        if frames == 600 {
            Debug.print("never landed")
            quit()
        }
    }
}
