// What a 2D camera follows: nothing at first, then a node, copied with it.
// Nothing moves the camera without a game.
class Main {
    static func main() {
        const eye = Camera2D("Eye")
        Main.show(eye)

        eye.follow = "Hero"
        eye.smoothing = 0.25
        eye.follow_x = 1.0
        eye.follow_y += 1.5
        const twin = eye.copy()
        twin.follow = ""
        Main.show(eye)
        Main.show(twin)
        Debug.print(eye.position.to_string())
    }

    static func show(eye: Camera2D) {
        Debug.print("[" + eye.follow + "] " + eye.smoothing.to_string() + " " + eye.follow_x.to_string() + " " + eye.follow_y.to_string())
    }
}
