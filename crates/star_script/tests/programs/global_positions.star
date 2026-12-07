// `global_position()` of nodes and `global_position_3d()` of 3D nodes:
// where they are in the world, as a new vector.
class Main {
    static func main() {
        const parent = Node("parent")
        parent.position = Vec2(10.0, 5.0)
        parent.scale = Vec2(2.0, 2.0)
        const child = Node("child")
        child.position = Vec2(1.0, 2.0)
        parent.add_child(child)
        Debug.print(child.global_position().to_string())
        Debug.print((child.global_position() == Vec2(child.global_x(), child.global_y())).to_string())

        // A copy: changing it does not move the node.
        const seen = child.global_position()
        seen.x = 0.0
        Debug.print(child.global_position().to_string())

        const base = Node3D("base")
        base.position_3d = Vec3(1.0, 2.0, 3.0)
        const top = Node3D("top")
        top.position_3d = Vec3(0.0, 1.0, -1.0)
        base.add_child(top)
        Debug.print(top.global_position_3d().to_string())
        Debug.print(top.global_position().to_string())
        Debug.print(top.global_position_3d().distance_to(base.global_position_3d()).to_string())
    }
}
