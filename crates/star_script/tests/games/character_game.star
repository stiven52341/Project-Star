// Two characters walk over a step until a wall stops them, then jump: one in
// 2D, read from a scene, and one in 3D. The game ends when both are back on
// the floor.
class Walker3D extends Node3D {
    init() {
        super.init("Walker3D")
        y = 1.1
        const solid = Body.capsule("character", 2.0, 0.5)
        solid.max_slope = 0.6
        body = solid
    }
}

class Block extends Node3D {
    init(name: string, x: float, y: float, width: float, height: float) {
        super.init(name)
        self.x = x
        self.y = y
        body = Body.box("static", width, height, 10.0)
    }
}

class CharacterGame extends Game {
    var frames = 0
    var stage = "walk"
    var hero: Node? = null
    var walker = Walker3D()

    override func start() {
        const level = Scene.load("levels/steps.scene")
        if level != null {
            add_child(level)
            hero = level.find_by_name("Hero")
            const solid = hero?.body
            if solid != null {
                Debug.print(solid.kind + " " + solid.step_height.to_string())
            }
        }
        add_child(Block("Ground3D", 0.0, -0.5, 40.0, 1.0))
        add_child(Block("Step3D", 3.0, 0.1, 2.0, 0.2))
        add_child(Block("Wall3D", 4.5, 2.0, 1.0, 4.0))
        add_child(walker)
    }

    override func update(delta: float) {
        frames += 1
        const flat = hero?.body
        const deep = walker.body
        if flat != null && deep != null {
            flat.velocity_x = 5.0
            deep.velocity_x = 5.0
            if stage == "walk" && flat.on_wall() && deep.on_wall() && flat.on_floor() && deep.on_floor() {
                Debug.print("stopped by the walls, over the steps: " + (is_over(hero, 1.4) && is_over(walker, 1.2)).to_string())
                Debug.print("not turned: " + (walker.rotation == 0.0).to_string())
                flat.velocity_y = 5.0
                deep.apply_impulse(0.0, 10.0)
                stage = "jump"
            } else if stage == "jump" && !flat.on_floor() && !deep.on_floor() {
                Debug.print("jumped")
                stage = "land"
            } else if stage == "land" && flat.on_floor() && deep.on_floor() && flat.touching().length() == 2 {
                Debug.print("landed: " + (is_over(hero, 1.4) && is_over(walker, 1.2)).to_string())
                quit()
            }
        }
        if frames == 900 {
            Debug.print("still in " + stage)
            quit()
        }
    }

    // Whether a character stands at a height, by the wall at 4.
    func is_over(node: Node?, height: float) -> bool {
        if node == null { return false }
        return node.x > 3.4 && node.x < 3.6 && node.y > height - 0.05 && node.y < height + 0.05
    }
}
