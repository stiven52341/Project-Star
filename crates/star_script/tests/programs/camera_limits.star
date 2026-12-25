// A 2D camera's dead zone and the limits of its view: none at first (null),
// each side on its own, copied with it, and free again with null.
class Main {
    static func main() {
        const eye = Camera2D("Eye")
        Main.show(eye)

        eye.dead_zone_width = 3.0
        eye.dead_zone_height += 1.5
        eye.limit_left = -10.0
        eye.limit_right = 40
        eye.limit_bottom = 0.0
        Main.show(eye)

        const twin = eye.copy()
        twin.limit_left = null
        twin.limit_top = (eye.limit_right ?? 0.0) / 2.0
        Main.show(twin)
        Main.show(eye)
        Debug.print((eye.limit_top == null).to_string())
    }

    static func show(eye: Camera2D) {
        Debug.print(eye.dead_zone_width.to_string() + " by " + eye.dead_zone_height.to_string() + ", " + Main.side(eye.limit_left) + " " + Main.side(eye.limit_right) + " " + Main.side(eye.limit_bottom) + " " + Main.side(eye.limit_top))
    }

    static func side(limit: float?) -> string {
        return limit?.to_string() ?? "free"
    }
}
