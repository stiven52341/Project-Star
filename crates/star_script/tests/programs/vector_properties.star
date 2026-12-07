// `position` and `scale` of nodes, and `position_3d` and `scale_3d` of 3D
// nodes, as vectors (decision 93): reading one gives a new vector with the
// node's values; assigning one copies its components into the node.

class Ship extends Sprite {
    var velocity = Vec2(2.0, -1.0)

    init() {
        super.init("Ship", "ship.png")
    }

    func step(delta: float) {
        position += velocity * delta
        self.scale *= 2.0
    }
}

class Main {
    static func main() {
        const ship = Ship()
        ship.x = 1.0
        ship.step(0.5)
        Debug.print(ship.position.to_string() + " " + ship.scale.to_string())
        Debug.print(ship.x.to_string() + " " + ship.scale_y.to_string())

        // A copy: changing it does not move the node.
        const where = ship.position
        where.x = 100.0
        Debug.print(ship.position.to_string() + " " + where.to_string())

        // Assigning copies the components: the vector stays its own.
        const target = Vec2(5.0, 6.0)
        ship.position = target
        target.y = 0.0
        Debug.print(ship.position.to_string())
        Debug.print((ship.position == Vec2(5.0, 6.0)).to_string())

        const box = Node3D("Box")
        box.position_3d = Vec3(1.0, 2.0, 3.0)
        box.scale_3d -= Vec3.ONE * 0.5
        box.position_3d += Vec3.FORWARD
        Debug.print(box.position_3d.to_string() + " " + box.scale_3d.to_string())
        Debug.print(box.position.to_string() + " " + box.z.to_string())

        const maybe: Node? = ship
        Debug.print(maybe?.position?.to_string() ?? "none")
        Debug.print(ship.position.distance_to(box.position).to_string())
    }
}
