// What a 3D camera follows and turns around: nothing at first, then a node,
// copied with it. Nothing moves the camera without a game.
class Main {
    static func main() {
        const eye = Camera3D("Eye")
        Main.show(eye)

        eye.follow = "Hero"
        eye.distance = 8
        eye.smoothing = 0.25
        eye.follow_x = 0.5
        eye.follow_y += 1.5
        eye.follow_z -= 1.0
        eye.turn_speed *= 2.0
        eye.min_pitch = -1.0
        eye.max_pitch = 0.0
        eye.up_action = "tilt_up"
        const twin = eye.copy()
        twin.follow = ""
        twin.left_action = twin.right_action
        twin.down_action = "tilt_down"
        Main.show(eye)
        Main.show(twin)
        Debug.print(eye.position_3d.to_string() + " " + eye.yaw.to_string())
    }

    static func show(eye: Camera3D) {
        Debug.print("[" + eye.follow + "] " + eye.distance.to_string() + " " + eye.smoothing.to_string() + " (" + eye.follow_x.to_string() + ", " + eye.follow_y.to_string() + ", " + eye.follow_z.to_string() + ")")
        Debug.print("  " + eye.turn_speed.to_string() + " from " + eye.min_pitch.to_string() + " to " + eye.max_pitch.to_string() + ": " + eye.left_action + " " + eye.right_action + " " + eye.up_action + " " + eye.down_action)
    }
}
