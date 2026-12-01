// The slice of its image a sprite shows, by name: none until the script
// names one, changed like any other field. Console programs have no
// images, so the name is all there is to see.
class Coin extends Sprite {
    init() {
        super.init("Coin", "sprites/items.png")
        slice = "coin"
    }
}

class Main {
    static func main() {
        const rock = Sprite("Rock", "sprites/rock.png")
        Debug.print("rock [" + rock.slice + "]")
        const coin = Coin()
        Debug.print("coin [" + coin.slice + "]")
        coin.slice = "gem"
        Debug.print("gem [" + coin.slice + "] " + (coin.slice == "gem").to_string())
        coin.slice = ""
        Debug.print("none [" + coin.slice + "]")
    }
}
