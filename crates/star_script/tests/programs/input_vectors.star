// `Input.vector(left, right, up, down)`: the movement four actions ask for,
// a new `Vec2` each call. Nothing is held here, so it is still.
class Main {
    static func main() {
        const move = Input.vector("left", "right", "up", "down")
        Debug.print(move.to_string())
        Debug.print(move.length().to_string())
        move.x = 5.0
        Debug.print(Input.vector("left", "right", "up", "down").to_string())
        const keys = ["left", "right", "up", "down"]
        Debug.print(Input.vector(keys[0], keys[1], keys[2], keys[3]).to_string())
    }
}
