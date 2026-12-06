// `copy()` (decision 92): by default a new object of the same class whose
// fields have the same values (objects and lists in them are shared); a
// class may write its own. `x.copy()` is of the class of `x`.

class Item {
    var name: string
    var tags: [string] = []
    var owner: Item? = null

    init(name: string) {
        self.name = name
    }
}

class Weapon extends Item {
    var damage = 3

    init(name: string) {
        super.init(name)
    }
}

class Deck {
    var cards: [int] = [1, 2]

    override func copy() -> Deck {
        const deck = Deck()
        deck.cards = []
        for card in cards {
            deck.cards.push(card)
        }
        return deck
    }
}

class Main {
    static func main() {
        const sword = Weapon("sword")
        sword.tags.push("sharp")
        const copy = sword.copy()
        copy.name = "copy"
        copy.damage = 5
        Debug.print(sword.name + " " + sword.damage.to_string() + " " + copy.name + " " + copy.damage.to_string())
        // A shallow copy: the list is the same list.
        copy.tags.push("shared")
        Debug.print(sword.tags.length().to_string() + " " + (copy == sword).to_string())
        Debug.print(copy.to_string())

        // Seen as its base, it is still copied as what it is.
        const item: Item = sword
        Debug.print(item.copy().to_string())

        const deck = Deck()
        const other = deck.copy()
        other.cards.push(3)
        Debug.print(deck.cards.length().to_string() + " " + other.cards.length().to_string())

        const red = Color(1.0, 0.0, 0.0, 1.0)
        const pink = red.copy()
        pink.g = 0.5
        Debug.print(red.to_string() + " " + pink.to_string())

        const options = TweenOptions()
        options.delay = 1.0
        const later = options.copy()
        options.delay = 2.0
        Debug.print(later.delay.to_string())

        const body = Body.circle("dynamic", 0.5)
        body.friction = 0.25
        const twin = body.copy()
        body.friction = 1.0
        Debug.print(twin.to_string() + " " + twin.radius.to_string() + " " + twin.friction.to_string())

        const nobody: Weapon? = null
        Debug.print((nobody?.copy() == null).to_string())
    }
}
