// A field or `var` checked with `!= null` or `is` is not `null` (or is of
// that class) inside the check, until it is assigned again.
class Enemy {
    var health = 3
    func hit() { health -= 1 }
}

class Boss extends Enemy {
    func roar() { Debug.print("roar") }
}

class Arena {
    var enemy: Enemy? = null
    var lives: int? = null

    func fight() {
        if self.enemy != null {
            self.enemy.hit()
            enemy.hit()
            Debug.print(enemy.health.to_string())
        }
        if enemy is Boss {
            enemy.roar()
        }
        if lives == null { return }
        Debug.print((lives + 1).to_string())
    }

    func restart() {
        self.enemy = Boss()
        if enemy == null { return }
        self.enemy.hit()
        Debug.print((self.enemy?.health ?? -1).to_string())
    }
}

class Main {
    static func main() {
        const arena = Arena()
        arena.fight()
        arena.enemy = Enemy()
        arena.lives = 2
        arena.fight()
        arena.restart()
        arena.fight()
        var name: string? = null
        if name == null { name = "Ana" }
        var first = "none"
        if name != null { first = name.to_upper() }
        Debug.print(first)
        var count = 0
        var current: Enemy? = Enemy()
        while current != null {
            count += 1
            current.hit()
            if current.health <= 0 { current = null }
        }
        Debug.print(count.to_string())
    }
}
