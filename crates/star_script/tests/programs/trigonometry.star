// Sines, cosines and the angle of a direction, of `float` and `double`.
// Results are rounded to three decimals, as each machine's last digits may
// differ, and a zero's sign is dropped (`-0.0 + 0.0` is `0.0`).
class Main {
    static func rounded(value: float) -> float {
        return (value * 1000.0).round() / 1000.0 + 0.0
    }

    static func main() {
        const quarter = 1.5707964
        Debug.print(rounded(0.0.sin()).to_string() + " " + rounded(0.0.cos()).to_string())
        Debug.print(rounded(quarter.sin()).to_string() + " " + rounded(quarter.cos()).to_string())
        Debug.print(rounded(0.5.sin()).to_string() + " " + rounded(0.5.cos()).to_string())

        // `y.atan2(x)`: the angle of the direction (x, y).
        Debug.print(rounded(1.0.atan2(1.0)).to_string())
        Debug.print(rounded(1.0.atan2(-1.0)).to_string())
        Debug.print(rounded(-1.0.atan2(0.0)).to_string())
        Debug.print(rounded(0.0.atan2(-2.0)).to_string())

        // Walking along a yaw: forward is -z, turned by the yaw.
        const yaw = 0.5
        const forward_x = -yaw.sin()
        const forward_z = -yaw.cos()
        Debug.print(rounded((-forward_x).atan2(-forward_z)).to_string())

        const precise: double = 2.0
        Debug.print((((precise.sin() * 1000.0).round()) / 1000.0).to_string() + " " + (((precise.cos() * 1000.0).round()) / 1000.0).to_string() + " " + (((precise.atan2(1.0) * 1000.0).round()) / 1000.0).to_string())
    }
}
