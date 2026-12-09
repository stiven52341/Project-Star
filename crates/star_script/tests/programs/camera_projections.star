// A 3D camera's projection: perspective at first, then parallel views
// with their size and the way oblique ones draw depth, copied with it.
class Main {
    static func main() {
        const eye = Camera3D("Eye")
        Debug.print(eye.projection + " " + eye.size.to_string() + " " + eye.oblique_depth.to_string())

        eye.projection = "orthographic"
        eye.size = 6.5
        Debug.print(eye.projection + " " + eye.size.to_string())

        eye.projection = "oblique"
        eye.oblique_angle = 1.5
        eye.oblique_depth = 1.0
        const twin = eye.copy()
        twin.oblique_depth = 0.25
        Debug.print(twin.projection + " " + twin.oblique_angle.to_string() + " " + twin.oblique_depth.to_string() + " " + eye.oblique_depth.to_string())
        Debug.print((eye.oblique_angle > 0.78 && eye.fov > 1.04).to_string())
    }
}
