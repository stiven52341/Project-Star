// `to_string()` of objects (decision 92): by default the class and its
// public fields, nodes by their name; a class may write its own.

class Enemy {
    var health: int
    var name: string
    private var secret = 7
    var target: Enemy? = null
    var scores: [int] = [1, 2]

    init(health: int, name: string) {
        self.health = health
        self.name = name
    }
}

class Boss extends Enemy {
    var phase = 2

    init(name: string) {
        super.init(10, name)
    }
}

// `super.to_string()` writes the object's own class.
class Minion extends Enemy {
    init() {
        super.init(1, "Mo")
    }

    override func to_string() -> string {
        return "Minion: " + super.to_string()
    }
}

class Label extends Node {
    init() {
        super.init("label")
    }

    override func to_string() -> string {
        return "Label " + name
    }
}

class Shelf {
    var item: Node = Label()
}

class Card {
    var value: int

    init(value: int) {
        self.value = value
    }

    override func to_string() -> string {
        return "Card " + value.to_string()
    }
}

class Joker extends Card {
    init() {
        super.init(0)
    }

    override func to_string() -> string {
        return "Joker, not " + super.to_string()
    }
}

class Hand {
    var cards: [Card] = []
    var ratio = 1.5
    var tags: [string] = ["a"]
}

class Hero extends Node {
    var health = 3

    init() {
        super.init("hero")
    }
}

class Main {
    static func main() {
        const enemy = Enemy(3, "Ana")
        Debug.print(enemy.to_string())
        enemy.target = Enemy(1, "Bo")
        Debug.print(enemy.to_string())
        Debug.print(Boss("Cid").to_string())

        // Objects inside run their own `to_string()`.
        const hand = Hand()
        hand.cards.push(Card(4))
        hand.cards.push(Joker())
        Debug.print(hand.to_string())

        Debug.print(Node("root").to_string() + " " + Sprite("Bat", "bat.png").to_string() + " " + Hero().to_string())
        Debug.print(Color(1.0, 0.5, 0.0, 1.0).to_string() + " " + Vec2(1.0, 2.0).to_string())
        Debug.print(TweenOptions().to_string())
        Debug.print(Body.circle("dynamic", 1.0).to_string())

        Debug.print(Minion().to_string())
        Debug.print(Shelf().to_string())

        const nobody: Enemy? = null
        Debug.print(nobody?.to_string() ?? "nobody")
    }
}
