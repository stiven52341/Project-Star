// A call between a check and a read may set a field back to `null`: the
// read stops the program with a clear message.
class Enemy {
    func hit() { Debug.print("hit") }
}

class Arena {
    var enemy: Enemy? = null

    func clear() { enemy = null }

    func fight() {
        if enemy != null {
            enemy.hit()
            self.clear()
            enemy.hit()
        }
    }
}

class Main {
    static func main() {
        const arena = Arena()
        arena.enemy = Enemy()
        arena.fight()
        Debug.print("never printed")
    }
}
