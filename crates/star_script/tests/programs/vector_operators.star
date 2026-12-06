// Arithmetic with vectors: each operation gives a new vector.
class Mover {
    var position = Vec2(0.0, 0.0)
    var velocity = Vec2(2.0, -1.0)

    func step(delta: float) {
        position += velocity * delta
    }
}

class Main {
    static func main() {
        const a = Vec2(1.0, 2.0)
        const b = Vec2(0.5, 0.5)
        Debug.print((a + b).to_string())
        Debug.print((a - b).to_string())
        Debug.print((a * 2).to_string())
        Debug.print((0.5 * a).to_string())
        Debug.print((a / 4.0).to_string())
        Debug.print((-a).to_string())
        Debug.print(a.to_string())

        const mover = Mover()
        mover.step(0.5)
        mover.step(0.5)
        Debug.print(mover.position.to_string())

        var point = Vec3(1.0, 2.0, 3.0)
        const before = point
        point *= 2
        point -= Vec3(1.0, 1.0, 1.0)
        point /= 2.0
        Debug.print(point.to_string() + " " + before.to_string())
        Debug.print((Vec3(1.0, 0.0, 0.0) + -Vec3(0.0, 1.0, 0.0) * 3.0).to_string())
    }
}
