// `value!` on a value that is `null` stops the program with a clear message.
class Enemy {
    func hit() { Debug.print("hit") }
}

class Arena {
    var enemy: Enemy? = null
}

class Main {
    static func main() {
        const arena = Arena()
        Debug.print("before")
        arena.enemy!.hit()
        Debug.print("after")
    }
}
