// `Vec2` and `Vec3`: objects with `float` components. Like every object
// they are shared; `copy()` makes an independent one.
class Mover {
    var position = Vec2(0.0, 0.0)
    var spot: Vec3? = null
}

class Main {
    static func main() {
        const a = Vec2(1.0, 2.0)
        const shared = a
        const copied = a.copy()
        shared.x = 5.0
        Debug.print(a.to_string())
        Debug.print(copied.to_string())
        copied.y += 0.5
        Debug.print((copied.x + copied.y).to_string())

        const mover = Mover()
        mover.position.x = 3.0
        mover.position.y -= 1.0
        Debug.print(mover.position.to_string())
        mover.spot = Vec3(1.0, 2.0, 3.0)
        Debug.print(mover.spot?.to_string() ?? "none")
        const spot = mover.spot
        if spot != null {
            const moved = spot.copy()
            moved.z = -0.25
            Debug.print(spot.to_string() + " " + moved.to_string())
        }
        Debug.print((a == shared).to_string() + " " + (a == copied).to_string())
    }
}
