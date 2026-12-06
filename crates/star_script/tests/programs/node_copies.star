// `copy()` of nodes (decision 92): a node out of any tree with copies of
// its children (each its own `copy()`), its own tags, color and body; the
// fields of a class of the program are copied as every object's.

class Hero extends Sprite {
    var health = 3
    var inventory: [string] = []

    init() {
        super.init("Hero", "hero.png")
    }
}

class Spawner extends Node {
    init() {
        super.init("Spawner")
    }

    override func copy() -> Node {
        return Node("Spawned")
    }
}

class Main {
    static func main() {
        const root = Node("root")
        const hero = Hero()
        hero.x = 2.0
        hero.health = 5
        hero.inventory.push("sword")
        hero.tags.push("player")
        hero.color = Color(1.0, 0.0, 0.0, 1.0)
        hero.body = Body.circle("dynamic", 0.5)
        const hand = Node("hand")
        hand.add_child(Sprite("Sword", "sword.png"))
        hero.add_child(hand)
        hero.add_child(Spawner())
        root.add_child(hero)

        const twin = hero.copy()
        Debug.print(twin.to_string() + " " + twin.health.to_string() + " " + twin.x.to_string() + " " + (twin.parent() == null).to_string())
        const children = twin.children()
        Debug.print(children.length().to_string() + " " + children[0].name + " " + children[0].children()[0].to_string() + " " + children[1].name)
        Debug.print(hero.children().length().to_string() + " " + (hero.parent() == root).to_string() + " " + (twin == hero).to_string())

        // Its own tags, color and body.
        twin.tags.push("copy")
        twin.color.g = 1.0
        Debug.print(hero.tags.length().to_string() + " " + twin.tags.length().to_string() + " " + hero.color.g.to_string())
        const body = twin.body
        if body != null {
            Debug.print(body.to_string() + " " + body.radius.to_string() + " " + (body == hero.body).to_string())
        }

        // The fields of the program's class: a shallow copy.
        twin.inventory.push("shield")
        Debug.print(hero.inventory.length().to_string())

        // A copy goes in a tree with `add_child`.
        root.add_child(twin)
        Debug.print(root.children().length().to_string())
    }
}
