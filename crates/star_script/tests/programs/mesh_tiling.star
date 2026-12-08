// How a mesh's image is tiled and moved: once and in place at first, set
// as vectors or one component at a time, kept by copies.
class Main {
    static func main() {
        const floor = Mesh("Floor", "plane")
        Debug.print(floor.tiling.to_string() + " " + floor.offset.to_string())

        floor.tiling = Vec2(8.0, 4.0)
        floor.offset_y = 0.25
        Debug.print(floor.tiling_x.to_string() + " " + floor.tiling_y.to_string() + " " + floor.offset.to_string())

        // Water flowing: its image moves a little every frame.
        floor.offset += Vec2(0.5, 0.0)
        floor.offset += Vec2(0.5, 0.0)
        Debug.print(floor.offset.to_string())

        const twin = floor.copy()
        twin.tiling_x = 2.0
        Debug.print(twin.tiling.to_string() + " " + floor.tiling.to_string() + " " + twin.offset.to_string())
    }
}
