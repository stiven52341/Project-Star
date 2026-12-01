// The point of a sprite placed at its node: its middle until the script
// gives it another, from 0 to 1 across and up.
class Tree extends Sprite {
    init() {
        super.init("Tree", "sprites/tree.png")
        anchor_y = 0.0
    }
}

class Main {
    static func main() {
        const rock = Sprite("Rock", "sprites/rock.png")
        Debug.print("rock " + rock.anchor_x.to_string() + " " + rock.anchor_y.to_string())
        const tree = Tree()
        tree.anchor_x -= 0.5
        Debug.print("tree " + tree.anchor_x.to_string() + " " + tree.anchor_y.to_string())
        tree.anchor_y = 1.0
        Debug.print("hanging " + tree.anchor_y.to_string())
    }
}
