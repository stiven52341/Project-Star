// Shaking cameras: it never moves their nodes, it ends with nothing left to
// shake, copies do not shake with the first, and a class can change it.
class Main {
    static func main() {
        const eye = Camera2D("Eye")
        eye.x = 3.0
        eye.shake(0.5, 0.25)
        eye.copy().shake(1, 2)
        Debug.print(eye.global_position().to_string())

        const deep = Camera3D("Deep")
        deep.z = 4.0
        deep.shake(0.2, 1.0)
        deep.shake(0.0, 0.0)
        Debug.print(deep.global_position_3d().to_string())

        const calm: Camera2D = CalmEye()
        calm.shake(8.0, 1.0)
        const maybe: Camera3D? = null
        maybe?.shake(1.0, 1.0)
        Debug.print("done")
    }
}

class CalmEye extends Camera2D {
    init() {
        super.init("Calm")
    }

    override func shake(strength: float, seconds: float) {
        Debug.print("half of " + strength.to_string() + " for " + seconds.to_string())
        super.shake(strength / 2.0, seconds)
    }
}
