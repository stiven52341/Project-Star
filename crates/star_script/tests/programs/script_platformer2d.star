// A character of a platform game: it runs with the actions left and right,
// and jumps with jump from a floor, higher the longer jump is held. Gravity
// pulls it down. A jump pressed a moment too early or too late still counts.
// Its image goes in a Sprite under it. Without a body of its own it makes a
// "character" one: a capsule that slides along walls and climbs steps.
class Platformer2D extends Node {
    // How fast it runs, in units a second.
    export var speed = 5.0
    // How fast it gains speed, in units a second each second (0 for at once).
    export var acceleration = 50.0
    // How fast it stops when neither left nor right is held (0 for at once).
    export var braking = 60.0
    // How fast it leaves the floor when it jumps, in units a second.
    export var jump_speed = 7.0
    // How much of its rise it loses when jump is let go: 0 for none, 1 for all.
    export var jump_cut = 0.5
    // For how long it can still jump after leaving a floor, in seconds.
    export var late_jump = 0.1
    // How long before landing a jump can be pressed, in seconds.
    export var early_jump = 0.1

    // Whether it is still rising from a jump.
    private var rising = false
    // The time left to jump off the last floor, and to land for the last
    // press of jump to count; negative when it is over.
    private var late_time_left = -1.0
    private var early_time_left = -1.0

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
            run(solid, Input.axis("left", "right"), delta)
            if Input.just_pressed("jump") {
                press_jump()
            }
            if Input.just_released("jump") {
                release_jump(solid)
            }
            jump(solid, solid.on_floor(), delta)
        }
    }

    // Brings its speed closer to the one asked for: direction goes from -1
    // (left) to 1 (right).
    func run(solid: Body, direction: float, delta: float) {
        const missing = direction * speed - solid.velocity_x
        var rate = acceleration
        if direction == 0.0 {
            rate = braking
        }
        if rate > 0.0 {
            const step = rate * delta
            solid.velocity_x += missing.max(-step).min(step)
        } else {
            solid.velocity_x += missing
        }
    }

    // Asks for a jump, which waits a moment for a floor.
    func press_jump() {
        early_time_left = early_jump
    }

    // Cuts short the jump it is rising from.
    func release_jump(solid: Body) {
        if rising && solid.velocity_y > 0.0 {
            solid.velocity_y *= 1.0 - jump_cut
        }
    }

    // Jumps if it was asked to and it stands on a floor, or just left it.
    func jump(solid: Body, on_floor: bool, delta: float) {
        if solid.velocity_y <= 0.0 {
            rising = false
        }
        // The frame after a jump may still find it on the floor.
        if on_floor && !rising {
            late_time_left = late_jump
        }
        if early_time_left >= 0.0 && late_time_left >= 0.0 {
            solid.velocity_y = jump_speed
            rising = true
            late_time_left = -1.0
            early_time_left = -1.0
        }
        late_time_left -= delta
        early_time_left -= delta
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

        if solid != null {
            Main.try_running(player, solid)
            Main.try_jumping(player, solid)
        }
    }

    static func try_running(player: Platformer2D, solid: Body) {
        // It gains speed little by little, up to its own, and stops faster.
        player.run(solid, 1.0, 0.0625)
        Debug.print("run " + solid.velocity_x.to_string())
        player.run(solid, 1.0, 0.0625)
        Debug.print("run " + solid.velocity_x.to_string())
        player.run(solid, 0.0, 0.0625)
        Debug.print("stop " + solid.velocity_x.to_string())
        // At once, without an acceleration.
        player.acceleration = 0.0
        player.run(solid, -1.0, 0.0625)
        Debug.print("at once " + solid.velocity_x.to_string())
    }

    static func try_jumping(player: Platformer2D, solid: Body) {
        // Let go while it rises, the jump is cut short; falling, it is not.
        player.press_jump()
        player.jump(solid, true, 0.0625)
        Debug.print("jump " + solid.velocity_y.to_string())
        player.release_jump(solid)
        Debug.print("cut " + solid.velocity_y.to_string())
        // Still near the floor, it does not jump again while it rises.
        player.press_jump()
        player.jump(solid, true, 0.0625)
        Debug.print("rising " + solid.velocity_y.to_string())
        solid.velocity_y = -2.0
        player.release_jump(solid)
        Debug.print("falling " + solid.velocity_y.to_string())

        // Pressed a moment before landing it jumps; long before, it does not.
        Main.land(player, solid, 1)
        Main.land(player, solid, 3)
        // Pressed a moment after leaving the floor too; long after, not.
        Main.fall(player, solid, 1)
        Main.fall(player, solid, 3)

        // Without margins, only from a floor.
        player.late_jump = 0.0
        player.early_jump = 0.0
        Main.land(player, solid, 0)
        Main.land(player, solid, 1)
        Main.fall(player, solid, 1)
    }

    // Presses jump in the air, and lands some frames later.
    static func land(player: Platformer2D, solid: Body, frames: int) {
        Main.wait_in_the_air(player, solid, 9)
        player.press_jump()
        Main.wait_in_the_air(player, solid, frames)
        player.jump(solid, true, 0.0625)
        Debug.print("early by " + frames.to_string() + ": " + (solid.velocity_y > 0.0).to_string())
    }

    // Leaves a floor, and presses jump some frames later.
    static func fall(player: Platformer2D, solid: Body, frames: int) {
        Main.wait_in_the_air(player, solid, 9)
        player.jump(solid, true, 0.0625)
        Main.wait_in_the_air(player, solid, frames - 1)
        player.press_jump()
        player.jump(solid, false, 0.0625)
        Debug.print("late by " + frames.to_string() + ": " + (solid.velocity_y > 0.0).to_string())
    }

    static func wait_in_the_air(player: Platformer2D, solid: Body, frames: int) {
        solid.velocity_y = -1.0
        for frame in 0..frames {
            player.jump(solid, false, 0.0625)
        }
    }
}
