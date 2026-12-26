// The mouse without a game window: it never moves, and capturing it only
// remembers what the program asked for.
class Main {
    static func main() {
        const moved = Input.mouse_motion()
        moved.x += 1.0
        Debug.print(moved.to_string() + " " + Input.mouse_motion().to_string())
        Debug.print(Input.is_mouse_captured().to_string())
        Input.capture_mouse(true)
        Debug.print(Input.is_mouse_captured().to_string())
        Input.capture_mouse(!Input.is_mouse_captured())
        Debug.print(Input.is_mouse_captured().to_string())

        const eye = Camera3D("Eye")
        eye.mouse_sensitivity *= 2.0
        Debug.print(eye.mouse_sensitivity.to_string() + " " + eye.copy().mouse_sensitivity.to_string())
    }
}
