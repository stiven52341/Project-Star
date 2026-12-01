// The part of its image a sprite shows, in pixels: the whole image until
// the script gives it a width and a height, changed like any other field.
class Coin extends Sprite {
    init() {
        super.init("Coin", "sprites/items.png")
        region_x = 16
        region_width = 16
        region_height = 16
    }
}

class Main {
    static func main() {
        const hero = Sprite("Hero", "sprites/hero.png")
        Debug.print("hero " + hero.region_x.to_string() + " " + hero.region_y.to_string() + " " + hero.region_width.to_string() + " " + hero.region_height.to_string())
        const coin = Coin()
        coin.region_x += 16
        coin.region_y = 32
        Debug.print("coin " + coin.region_x.to_string() + " " + coin.region_y.to_string() + " " + coin.region_width.to_string() + " " + coin.region_height.to_string())
        // A width of 0 is the whole image again.
        coin.region_width = 0
        Debug.print("whole " + (coin.region_width == 0).to_string())
    }
}
