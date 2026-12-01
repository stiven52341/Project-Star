// Sprites made while a game runs start as the settings of their image say:
// the crate's (32 x 16 pixels, 16 per unit, pixelated, standing on its
// node) and an image without settings, which starts as always.
class ImageGame extends Game {
    override func start() {
        const box = Sprite("Crate", "levels/crate.png")
        Debug.print("crate " + box.pixelated.to_string() + " " + box.width.to_string() + " " + box.height.to_string() + " " + box.anchor_x.to_string() + " " + box.anchor_y.to_string())
        const plain = Sprite("Plain", "levels/plain.png")
        Debug.print("plain " + plain.pixelated.to_string() + " " + plain.width.to_string() + " " + plain.anchor_y.to_string())
        add_child(box)
    }

    override func update(delta: float) {
        quit()
    }
}
