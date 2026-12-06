// `value!` gives a value that may be `null` without its `null`.
class Enemy {
    var health = 3
    func hit() { health -= 1 }
}

class Arena {
    var enemy: Enemy? = null
    var round: int? = null
}

class Main {
    static func main() {
        const arena = Arena()
        arena.enemy = Enemy()
        arena.round = 2
        arena.enemy!.hit()
        arena.enemy!.health -= 1
        Debug.print(arena.enemy!.health.to_string())
        const next: int = arena.round! + 1
        Debug.print(next.to_string())
        const names: [string?] = ["Ana", null]
        Debug.print(names[0]!.to_upper())
    }
}
