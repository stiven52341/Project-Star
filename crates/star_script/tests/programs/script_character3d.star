// A character of a 3D game: it walks with the actions left, right, up and
// down as the game's 3D camera sees them (up walks away from it), and jumps
// with jump only while it stands on a floor. Gravity pulls it down.
// What it looks like goes in 3D nodes under it, which turn to face where it
// walks. The character itself never turns, so its camera can be under it too.
// Without a body of its own it makes a capsule two units tall that does not
// tip over and does not stick to walls.
class Character3D extends Node3D {
    // How fast it walks, in units a second.
    export var speed = 5.0
    // How fast it leaves the floor when it jumps, in units a second.
    export var jump_speed = 6.0

    init() {
        super.init("Character3D")
    }

    override func start() {
        if body == null {
            const capsule = Body.capsule("dynamic", 2.0, 0.5)
            capsule.fixed_rotation = true
            capsule.friction = 0.0
            body = capsule
        }
    }

    override func update(delta: float) {
        walk(Input.vector("left", "right", "up", "down"))
        const solid = body
        if solid != null && Input.just_pressed("jump") && solid.on_floor() {
            solid.velocity_y = jump_speed
        }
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
    static func main() {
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
