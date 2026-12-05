// A sprite that plays a clip of slices of different sizes, then one of
// cells. The crate's image has 16 pixels per unit, so each slice gives the
// sprite its own size: the lid (32 x 4 pixels) is 2 x 0.25, the side
// (16 x 16) is 1 x 1. A slice is shown whole (one cell); a clip of cells
// leaves the slice and cuts the sheet again. Clips move on with the time
// of each frame, so the game only prints what does not depend on it.
class Crate extends Sprite {
    var updates = 0
    var shut_on = 0
    var done = false

    init() {
        super.init("Crate", "levels/crate.png")
        frames = "levels/crate.frames"
        play("open")
    }

    func look() -> string {
        return "\"" + slice + "\" " + width.to_string() + " " + height.to_string() + " " + columns.to_string() + "x" + rows.to_string() + " " + frame.to_string()
    }

    override func update(delta: float) {
        updates += 1
        if updates == 2 {
            Debug.print("open " + look())
        }
        if updates == shut_on {
            Debug.print("shut " + look())
            done = true
        }
    }

    override func animation_finished(name: string) {
        Debug.print("finished " + name + " " + look())
        play("shut")
        // The clip of cells shows its frame after the next update.
        shut_on = updates + 2
    }
}

class SliceClipGame extends Game {
    var crate = Crate()
    var frames_played = 0

    override func start() {
        add_child(crate)
    }

    override func update(delta: float) {
        frames_played += 1
        if crate.done {
            quit()
        } else if frames_played == 600 {
            Debug.print("the clip never ended")
            quit()
        }
    }
}
