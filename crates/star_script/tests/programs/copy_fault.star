// A `copy()` a class writes may give an object of another class: a call
// through a subclass, which promises one of its class, stops the game.

class Shape {
}

class Circle extends Shape {
    override func copy() -> Shape {
        return Shape()
    }
}

class Main {
    static func main() {
        const shape: Shape = Circle()
        Debug.print(shape.copy().to_string())
        const circle = Circle().copy()
        Debug.print("never printed")
    }
}
