// `velocity` and `velocity_3d` of bodies as vectors (decision 93): reading
// gives a new vector, assigning copies its components into the body.
class Main {
    static func main() {
        const ball = Node("ball")
        ball.body = Body.circle("dynamic", 0.5)
        const body = ball.body!
        body.velocity = Vec2(3.0, 4.0)
        Debug.print(body.velocity.to_string() + " " + body.velocity_x.to_string())
        body.velocity += Vec2.DOWN * 2.0
        Debug.print(body.velocity.to_string())
        Debug.print(body.velocity.length().to_string())

        const seen = body.velocity
        seen.y = 100.0
        Debug.print(body.velocity.to_string())
        Debug.print(ball.body?.velocity?.to_string() ?? "none")

        const empty = Node("empty")
        Debug.print(empty.body?.velocity?.to_string() ?? "none")

        const cube = Body.box("dynamic", 1.0, 1.0, 1.0)
        cube.velocity_3d = Vec3.FORWARD * 2.0
        cube.velocity_3d -= Vec3.UP
        Debug.print(cube.velocity_3d.to_string() + " " + cube.velocity.to_string())
        Debug.print(cube.copy().velocity_3d.to_string())
    }
}
