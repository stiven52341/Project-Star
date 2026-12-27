// Translated from a blueprint: change the blueprint, not this code.
class Tally extends Node {
    var count = 0
    var sum = 0
    export var aim = Vec2(1.0, 0.5)

    init() {
        super.init("Tally")
    }

    func total(values: [int]) -> int {
        sum = 0
        for element_4 in values {
            sum = sum + element_4
        }
        return sum
    }

    func parity(value: int) -> string {
        if (value % 2) == 0 {
            return "even"
        } else {
            return "odd"
        }
    }

    override func update(delta: float) {
        count = count + 1
        Debug.print(parity(count))
        translate(1.0, delta * 2.0)
    }

    func drift() -> Vec2 {
        return aim + Vec2(0.5, -1.0)
    }

    func lift(height: float) -> Vec3 {
        return Vec3(0.0, height, height)
    }

    func flat(across: float) -> Vec2 {
        return Vec2(across, 0.0)
    }

    func above() -> string {
        const present_2 = parent()
        if present_2 != null {
            return present_2.name
        } else {
            return "nobody"
        }
    }
}

class Main {
    static func main() {
        const level = Node("Level")
        const tally = Tally()
        level.add_child(tally)
        Debug.print(tally.total([1, 2, 3, 4]).to_string())
        Debug.print(tally.total([]).to_string())
        for frame in 0..3 {
            tally.update(0.25)
        }
        Debug.print(tally.count.to_string() + " " + tally.x.to_string() + " " + tally.y.to_string())
        Debug.print(tally.drift().to_string())
        Debug.print(tally.lift(2.5).to_string() + " " + tally.flat(-1.0).to_string())
        Debug.print(tally.above() + " " + Tally().above())
    }
}
