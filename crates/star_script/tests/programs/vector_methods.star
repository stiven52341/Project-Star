// The methods and constants of vectors.
class Main {
    static func main() {
        const side = Vec2(3.0, 4.0)
        Debug.print(side.length())
        Debug.print(side.length_squared())
        Debug.print(side.normalized().to_string())
        Debug.print(Vec2.ZERO.normalized().to_string())
        Debug.print(side.dot(Vec2(2.0, -1.0)))
        Debug.print(side.distance_to(Vec2(0.0, 0.0)))
        Debug.print(Vec2(0.0, 10.0).lerp(Vec2(4.0, 0.0), 0.25).to_string())
        Debug.print(Vec2.UP.angle())
        Debug.print(Vec2.LEFT.rotated(0.0).to_string())
        Debug.print(side.to_string())

        // Each constant is a new vector: changing one changes no other.
        const up = Vec2.UP
        up.y = 5.0
        Debug.print(Vec2.UP.to_string() + " " + up.to_string())
        Debug.print((Vec2.ONE == Vec2(1.0, 1.0)).to_string())
        Debug.print((Vec2.RIGHT + Vec2.DOWN).to_string())
        Debug.print((side.ZERO).to_string())

        const box = Vec3(2.0, 3.0, 6.0)
        Debug.print(box.length())
        Debug.print(box.normalized().length())
        Debug.print(Vec3.RIGHT.cross(Vec3.UP).to_string())
        Debug.print(Vec3.FORWARD.to_string() + " " + Vec3.BACK.to_string())
        Debug.print(Vec3.ZERO.lerp(box, 0.5).to_string())
        Debug.print(box.dot(Vec3.ONE))
        Debug.print(Vec3.LEFT.distance_to(Vec3.RIGHT))
    }
}
