// `==` between objects runs `equals` (decision 92): by default the same
// object, unless the class writes its own.

class Ticket {
    var number: int

    init(number: int) {
        self.number = number
    }
}

class Point {
    var x: int
    var y: int

    init(x: int, y: int) {
        self.x = x
        self.y = y
    }

    override func equals(other: Point) -> bool {
        return x == other.x && y == other.y
    }
}

class ColoredPoint extends Point {
    var color: string

    init(x: int, y: int, color: string) {
        super.init(x, y)
        self.color = color
    }

    override func equals(other: Point) -> bool {
        if other is ColoredPoint {
            return super.equals(other) && color == other.color
        }
        return false
    }
}

// A subclass may override the `equals` its base got without writing it.
class Shape {
}

class Square extends Shape {
    var side: int

    init(side: int) {
        self.side = side
    }

    override func equals(other: Shape) -> bool {
        return other is Square && side == other.side
    }
}

// Nodes too: their `equals` comes from `Node`.
class Tagged extends Node {
    init(name: string) {
        super.init(name)
    }

    override func equals(other: Node) -> bool {
        return name == other.name
    }
}

class Main {
    static func main() {
        const ticket = Ticket(1)
        const same = ticket
        Debug.print((ticket == same).to_string() + " " + (ticket == Ticket(1)).to_string() + " " + ticket.equals(same).to_string())

        Debug.print((Point(1, 2) == Point(1, 2)).to_string() + " " + (Point(1, 2) != Point(2, 1)).to_string())
        Debug.print((ColoredPoint(1, 2, "red") == ColoredPoint(1, 2, "red")).to_string() + " " + (ColoredPoint(1, 2, "red") == ColoredPoint(1, 2, "blue")).to_string())
        // Each side runs its own `equals`.
        const plain: Point = Point(1, 2)
        const colored: Point = ColoredPoint(1, 2, "red")
        Debug.print((plain == colored).to_string() + " " + (colored == plain).to_string())

        // `null` is handled before `equals` runs.
        var maybe: Point? = null
        Debug.print((maybe == null).to_string() + " " + (maybe == plain).to_string() + " " + (plain == maybe).to_string())
        maybe = Point(1, 2)
        Debug.print((maybe == plain).to_string() + " " + (maybe != null).to_string())

        // Lists compare their elements with `equals`.
        Debug.print(([Point(1, 2), Point(3, 4)] == [Point(1, 2), Point(3, 4)]).to_string() + " " + ([Ticket(1)] == [Ticket(1)]).to_string())

        // Vectors && colors compare their components.
        Debug.print((Vec2(1.0, 2.0) == Vec2(1.0, 2.0)).to_string() + " " + (Vec3(1.0, 2.0, 3.0) == Vec3(1.0, 2.0, 0.0)).to_string() + " " + (Color(1.0, 0.0, 0.0, 1.0) == Color(1.0, 0.0, 0.0, 1.0)).to_string())

        // Nodes are equal only to themselves.
        const node = Node("hero")
        Debug.print((node == Node("hero")).to_string() + " " + (node == node).to_string())

        Debug.print((Square(2) == Square(2)).to_string() + " " + (Square(2) == Shape()).to_string() + " " + (Shape() == Shape()).to_string())
        Debug.print((Tagged("a") == Tagged("a")).to_string() + " " + (Tagged("a") == Node("a")).to_string() + " " + (Node("a") == Tagged("a")).to_string())
        Debug.print([Point(1, 2), Point(3, 4)].contains(Point(3, 4)).to_string() + " " + [Ticket(1)].contains(Ticket(1)).to_string())
    }
}
